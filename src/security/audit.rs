//! Typed events for the durable, tamper-evident Linux audit ledger.

mod anchor;
mod chain;
mod ledger;

pub const POLICY_SCHEMA_FOUR: &str = "policy_schema_4";

use std::io;
use std::path::{Path, PathBuf};

use rustix::fd::AsFd;
use rustix::fs::{FileType, Stat, fstat};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::policy::ExecutionMode;
use ledger::Ledger;

pub use crate::core::lifecycle::{AuditAction, AuditPhase};

/// Typed, bounded job metadata. Raw command arguments, environment values,
/// stdout, stderr and bearer credentials never enter the audit ledger.
pub struct JobAuditInfo<'a> {
    pub job_id: &'a str,
    pub argv_sha256: &'a str,
    pub cwd: &'a Path,
    pub timeout_seconds: u64,
    pub max_output_bytes: usize,
    pub state: &'a str,
    pub stdout_bytes: usize,
    pub stderr_bytes: usize,
    pub yolo: bool,
    pub effective_mode: &'static str,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuditLimits {
    segment_bytes: u64,
    total_bytes: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    retain_history: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    session_only: bool,
}

impl Default for AuditLimits {
    fn default() -> Self {
        Self {
            segment_bytes: 4 * 1024 * 1024,
            total_bytes: 32 * 1024 * 1024,
            retain_history: false,
            session_only: false,
        }
    }
}

impl AuditLimits {
    pub fn retains_history(self) -> bool {
        self.retain_history
    }

    pub fn session_only(self) -> bool {
        self.session_only
    }

    pub fn from_config(document: &Value) -> io::Result<Self> {
        let defaults = Self::default();
        // Explicit local opt-in only. Legacy configurations and serialized
        // worker launch specifications retain their existing hard quota.
        let retain_history = document
            .get("audit_retain_history")
            .map_or(Ok(false), |value| {
                value.as_bool().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "Invalid audit retention mode")
                })
            })?;
        let field = |name: &str, default, minimum, maximum| {
            document.get(name).map_or(Ok(default), |value| {
                value
                    .as_u64()
                    .filter(|value| (minimum..=maximum).contains(value))
                    .ok_or_else(|| {
                        io::Error::new(io::ErrorKind::InvalidInput, "Invalid audit capacity")
                    })
            })
        };
        let total_bytes = field(
            "max_audit_dir_bytes",
            defaults.total_bytes,
            512,
            256 * 1024 * 1024,
        )?;
        let segment_bytes = field(
            "max_audit_file_bytes",
            if retain_history { 64 * 1024 * 1024 } else { defaults.segment_bytes },
            512,
            64 * 1024 * 1024,
        )?;
        Ok(Self {
            segment_bytes: if retain_history { segment_bytes } else { segment_bytes.min(total_bytes) },
            total_bytes,
            retain_history,
            session_only: !retain_history,
        })
    }
}

/// Identity and location recorded by the writer after staging and syncing a file.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StageProof {
    pub root: PathBuf,
    pub parent: PathBuf,
    pub directory: [u64; 2],
    pub name: String,
    pub file: [u64; 2],
    pub size: u64,
    pub modified: [i64; 2],
    pub created: [i64; 2],
    pub uid: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub host_parent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fs: Option<super::durable_id::DurableFs>,
}

enum EventDetails<'a> {
    File {
        proof: Option<&'a StageProof>,
        yolo: bool,
        effective_mode: Option<&'static str>,
    },
    Job(JobAuditInfo<'a>),
}

#[derive(Debug)]
pub struct AuditSink(Ledger);

impl AuditSink {
    pub fn open(path: &Path) -> io::Result<Self> {
        Self::open_with_limits(path, AuditLimits::default())
    }

    pub fn open_with_limits(path: &Path, limits: AuditLimits) -> io::Result<Self> {
        Ledger::open(path, limits).map(Self)
    }

    pub fn legacy_rollback_tip(path: &Path) -> io::Result<Option<(u64, String)>> {
        Ledger::legacy_rollback_tip(path)
    }

    pub fn restore_legacy_tip(path: &Path, previous: &(u64, String)) -> io::Result<()> {
        Ledger::restore_legacy_tip(path, previous)
    }

    pub fn check_binding(&self) -> io::Result<()> {
        self.0.check_binding()
    }

    pub fn identity(&self) -> io::Result<[u64; 4]> {
        self.0.identity()
    }

    pub fn record(
        &self,
        principal: &str,
        action: AuditAction,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        self.record_event(
            principal,
            action,
            phase,
            unix_seconds,
            EventDetails::File {
                proof: None,
                yolo: false,
                effective_mode: None,
            },
        )
    }

    pub fn record_stage(
        &self,
        principal: &str,
        action: AuditAction,
        phase: AuditPhase,
        unix_seconds: u64,
        proof: &StageProof,
    ) -> io::Result<()> {
        self.record_event(
            principal,
            action,
            phase,
            unix_seconds,
            EventDetails::File {
                proof: Some(proof),
                yolo: false,
                effective_mode: None,
            },
        )
    }

    pub fn record_yolo_mutation(
        &self,
        principal: &str,
        action: AuditAction,
        phase: AuditPhase,
        unix_seconds: u64,
        proof: Option<&StageProof>,
    ) -> io::Result<()> {
        self.record_event(
            principal,
            action,
            phase,
            unix_seconds,
            EventDetails::File {
                proof,
                yolo: true,
                effective_mode: None,
            },
        )
    }

    /// Journal an admitted mutation, including its durable staging proof.
    /// Mode is supplied by trusted admission, never by request arguments.
    pub fn record_mutation_mode(
        &self,
        principal: &str,
        action: AuditAction,
        phase: AuditPhase,
        unix_seconds: u64,
        proof: Option<&StageProof>,
        mode: ExecutionMode,
    ) -> io::Result<()> {
        let effective_mode = match mode.audit_mode() {
            Some("yolo") => "legacy_scoped_yolo",
            Some(mode) => mode,
            None if mode == ExecutionMode::Standard => "standard",
            None => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "mutation mode is not admitted",
                ));
            }
        };
        self.record_event(
            principal,
            action,
            phase,
            unix_seconds,
            EventDetails::File {
                proof,
                yolo: mode != ExecutionMode::Standard,
                effective_mode: Some(effective_mode),
            },
        )
    }

    pub fn verify_read_only_active(path: &Path) -> io::Result<()> {
        Ledger::verify_read_only_active(path)
    }

    pub fn record_runtime_mode(
        &self,
        principal: &str,
        tool: &str,
        mode: &str,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        validate_principal(principal)?;
        self.0.append(json!({
            "principal": principal,
            "tool": tool,
            "phase": phase.label(),
            "unix_seconds": unix_seconds,
            "yolo": matches!(mode, "yolo" | "broad_yolo" | "native_yolo"),
            "effective_mode": if mode == "yolo" { "legacy_scoped_yolo" } else { mode },
        }))
    }

    /// Ordinary RPC activity is session-scoped; the authenticated session
    /// tracker owns its lifetime. Local security transitions use the
    /// separate durable record_runtime_mode API.
    pub fn record_activity_mode(
        &self,
        principal: &str,
        tool: &str,
        mode: &str,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        validate_principal(principal)?;
        if self.0.session_only() {
            self.0.check_binding()
        } else {
            self.record_runtime_mode(principal, tool, mode, phase, unix_seconds)
        }
    }

    pub fn record_global_authorization(
        &self,
        generation: &str,
        mode: &str,
        interrupted_generation: Option<&str>,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        self.0.append(json!({
            "principal": "local_operator",
            "tool": "global_authorization",
            "phase": phase.label(),
            "unix_seconds": unix_seconds,
            "requested_mode": mode,
            "policy_revision": generation,
            "recovers_policy_revision": interrupted_generation,
            "yolo": mode == "yolo",
        }))
    }

    /// The migration intent is a one-way compatibility boundary, even
    /// when a crash leaves the policy file on its previous schema.
    pub fn has_schema_four_migration(path: &Path) -> io::Result<bool> {
        let mut migrated = false;
        Ledger::inspect_transitions(path, |record| {
            migrated |= record["tool"] == POLICY_SCHEMA_FOUR && record["phase"] == "intent";
        })?;
        Ok(migrated)
    }

    pub fn verify_mode_approvals(path: &Path, expected: &[(&str, &str, &str)]) -> io::Result<()> {
        Self::verify_client_policy(path, expected, &[], true)
    }

    pub fn verify_client_policy(
        path: &Path,
        expected: &[(&str, &str, &str)],
        disabled: &[(&str, bool)],
        schema_four: bool,
    ) -> io::Result<()> {
        let mut approvals: std::collections::HashMap<_, _> = expected
            .iter()
            .map(|&(principal, revision, mode)| (principal, (revision, mode, false)))
            .collect();
        let mut activation: std::collections::HashMap<_, _> = disabled
            .iter()
            .map(|&(principal, disabled)| (principal, (disabled, true)))
            .collect();
        let mut migrated = false;
        Ledger::inspect_transitions(path, |record| {
            if record["tool"] == POLICY_SCHEMA_FOUR && record["phase"] == "intent" {
                migrated = true;
            }
            if record["phase"] != "success" {
                return;
            }
            let Some(principal) = record["principal"].as_str() else {
                return;
            };
            match record["tool"].as_str() {
                Some("yolo_transition") => {
                    if let Some((revision, mode, matched)) = approvals.get_mut(principal) {
                        *matched = record["requested_mode"].as_str() == Some(*mode)
                            && record["policy_revision"].as_str() == Some(*revision);
                    }
                }
                Some("schema4_client_enable" | "schema4_client_disable") => {
                    if let Some((disabled, matched)) = activation.get_mut(principal) {
                        *matched = *disabled == (record["tool"] == "schema4_client_disable");
                    }
                }
                _ => (),
            }
        })?;
        if migrated && !schema_four {
            return Err(io::Error::other(
                "Authorization policy predates audited schema 4 migration",
            ));
        }
        if activation.values().any(|(_, matched)| !matched) {
            return Err(io::Error::other(
                "Client activation state conflicts with the audit ledger",
            ));
        }
        if approvals.values().any(|(_, _, matched)| !matched) {
            return Err(io::Error::other(
                "Execution mode has no matching successful audit transition",
            ));
        }
        Ok(())
    }

    pub fn record_mode(
        &self,
        principal: &str,
        previous: &str,
        requested: &str,
        revision: &str,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        validate_principal(principal)?;
        self.0.append(json!({
            "principal": principal,
            "tool": "yolo_transition",
            "phase": phase.label(),
            "unix_seconds": unix_seconds,
            "actor_uid": rustix::process::geteuid().as_raw(),
            "previous_mode": previous,
            "requested_mode": requested,
            "policy_revision": revision,
            "yolo": matches!(requested, "yolo" | "broad_yolo" | "yolo_native" | "native_yolo" | "native_yolo_preset"),
        }))
    }

    pub fn record_protected_paths(
        &self,
        operation: &str,
        rule: &str,
        path_hash: &str,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        self.0.append(json!({
            "principal": "local_operator",
            "tool": "protected_paths",
            "phase": phase.label(),
            "unix_seconds": unix_seconds,
            "actor_uid": rustix::process::geteuid().as_raw(),
            "operation": operation,
            "rule": rule,
            "path_sha256": path_hash,
        }))
    }

    pub fn record_skill_change(
        &self,
        operation: &str,
        name: &str,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        self.record_skill_change_for(operation, name, None, phase, unix_seconds)
    }

    pub fn record_skill_change_for(
        &self,
        operation: &str,
        name: &str,
        client: Option<&str>,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        self.0.append(json!({
            "principal": "local_operator", "tool": "skills_admin", "target_client": client,
            "phase": phase.label(), "unix_seconds": unix_seconds,
            "operation": operation, "skill": name,
        }))
    }

    pub fn record_managed_skill_change(
        &self, operation: &str, name: &str, identity: (&str, Option<&str>, &str),
        phase: AuditPhase, unix_seconds: u64,
    ) -> io::Result<()> {
        self.0.append(json!({
            "principal": "local_operator", "tool": "skills_admin", "phase": phase.label(),
            "unix_seconds": unix_seconds, "operation": operation, "skill": name,
            "artifact_sha256": identity.0, "previous_sha256": identity.1, "source_sha256": identity.2,
        }))
    }

    pub fn record_config_import(
        &self,
        ids: &std::collections::BTreeSet<String>,
        digests: &[String],
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        self.0.append(json!({
            "principal":"local_operator","tool":"upstream_admin",
            "phase":phase.label(),"unix_seconds":unix_seconds,
            "operation":"config-import","servers":ids,"approval_sha256":digests,
        }))
    }

    pub fn record_native_provider_change(
        &self,
        operation: &str,
        server: &str,
        previous_version: Option<&str>,
        identity_sha256: &str,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        self.0.append(json!({
            "principal":"local_operator", "tool":"upstream_admin",
            "phase":phase.label(), "unix_seconds":unix_seconds,
            "operation":operation, "server":server,
            "previous_version":previous_version, "identity_sha256":identity_sha256,
        }))
    }

    pub fn record_upstream_change(
        &self,
        operation: &str,
        server: &str,
        client: Option<&str>,
        tool: Option<&str>,
        phase: AuditPhase,
        unix_seconds: u64,
    ) -> io::Result<()> {
        self.0.append(json!({
            "principal":"local_operator", "tool":"upstream_admin",
            "phase":phase.label(), "unix_seconds":unix_seconds, "operation":operation,
            "server":server, "target_client":client, "target_tool":tool,
        }))
    }

    pub fn compact_stage(&self, principal: &str, proof: &StageProof) -> io::Result<bool> {
        self.0.compact_stage(principal, proof)
    }

    pub fn pending_stages(&self) -> io::Result<Vec<(String, StageProof)>> {
        Ok(self.0.inspection(true)?.stages)
    }

    pub fn export_head(path: &Path, out: &Path) -> io::Result<()> {
        Ledger::export_anchor(path)?.write(out)
    }

    pub fn verify_anchor(path: &Path, anchor_path: &Path) -> io::Result<Value> {
        let anchor = anchor::Anchor::read(anchor_path)?;
        let inspection = Ledger::verify_anchor(path, &anchor)?;
        Self::inspection_json(inspection)
    }

    pub fn inspect(path: &Path, include_records: bool) -> io::Result<Value> {
        Self::inspection_json(Ledger::inspect_path(path, include_records)?)
    }

    pub fn recover_legacy_identity(path: &Path, limits: AuditLimits) -> io::Result<Value> {
        Self::inspection_json(Ledger::recover_legacy_identity(path, limits)?)
    }

    pub fn migrate_verified(source: &Path, dest: &Path, limits: AuditLimits) -> io::Result<()> {
        Ledger::migrate_verified(source, dest, limits)
    }

    /// Keep only a fixed number of verified events for local inspection.
    pub fn recent(path: &Path) -> io::Result<Vec<Value>> {
        let mut events = std::collections::VecDeque::with_capacity(40);
        Ledger::inspect_transitions(path, |event| {
            if events.len() == 40 {
                events.pop_front();
            }
            let mut view = json!({
                "time": event["unix_seconds"],
                "client": event["principal"],
                "tool": event["tool"],
                "phase": event["phase"],
                "mode": event["effective_mode"],
            });
            // Only verified, already-recorded metadata. Never return raw
            // credential, argument, environment or file-content fields.
            for key in [
                "sequence",
                "job_id",
                "argv_sha256",
                "timeout_seconds",
                "max_output_bytes",
                "state",
                "stdout_bytes",
                "stderr_bytes",
            ] {
                if let Some(value) = event.get(key) {
                    view[key] = value.clone();
                }
            }
            events.push_back(view);
        })?;
        Ok(events.into())
    }

    fn inspection_json(result: ledger::Inspection) -> io::Result<Value> {
        Ok(json!({
            "schema_version": 1,
            "status": "verified",
            "sequence": result.sequence,
            "hash": result.hash,
            "segments": result.segments,
            "bytes": result.bytes,
            "records": result.records,
        }))
    }

    pub fn rotate(path: &Path, limits: AuditLimits) -> io::Result<()> {
        Ledger::open(path, limits)?.rotate()
    }

    pub fn record_job(
        &mut self,
        principal: &str,
        action: AuditAction,
        phase: AuditPhase,
        unix_seconds: u64,
        details: JobAuditInfo<'_>,
    ) -> io::Result<()> {
        if details.job_id.len() != 32
            || !details
                .job_id
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            || details.argv_sha256.len() != 64
            || !details.argv_sha256.bytes().all(|b| b.is_ascii_hexdigit())
            || !details.cwd.is_absolute()
            || details.cwd.as_os_str().as_encoded_bytes().len() > 4096
            || details.max_output_bytes > 16 * 1024 * 1024
            || details.stdout_bytes > details.max_output_bytes
            || details.stderr_bytes > details.max_output_bytes
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid audit job metadata",
            ));
        }
        validate_principal(principal)?;
        if !matches!(action, AuditAction::JobStart | AuditAction::JobCancel) {
            return Err(invalid_audit());
        }
        // The job subsystem persists its HMAC-authenticated starting,
        // cancellation and terminal receipts before their corresponding
        // effects/acknowledgments. In session mode the receipt is the durable
        // recovery state, not an additional historical activity record.
        // Retain validation and fail closed on a changed ledger binding.
        if self.0.session_only() {
            return self.0.check_binding();
        }
        self.record_event(
            principal,
            action,
            phase,
            unix_seconds,
            EventDetails::Job(details),
        )
    }

    fn record_event(
        &self,
        principal: &str,
        action: AuditAction,
        phase: AuditPhase,
        unix_seconds: u64,
        details: EventDetails<'_>,
    ) -> io::Result<()> {
        validate_principal(principal)?;

        let tool = match action {
            AuditAction::WriteFile => "write_file",
            AuditAction::ApplyPatch => "apply_patch",
            AuditAction::JobStart => "job_start",
            AuditAction::JobCancel => "job_cancel",
            AuditAction::StageCleanup => "stage_cleanup",
        };
        let make_event = || {
            serde_json::json!({
                "principal": principal,
                "tool": tool,
                "phase": phase.label(),
                "unix_seconds": unix_seconds,
            })
        };
        match details {
            EventDetails::File {
                proof,
                yolo,
                effective_mode,
            } => self.0.record_file_event(
                || {
                    let mut event = make_event();
                    if let Some(proof) = proof {
                        event["staging"] = serde_json::to_value(proof)?;
                    }
                    if let Some(mode) = effective_mode {
                        event["effective_mode"] = mode.into();
                        event["yolo"] = yolo.into();
                    } else if yolo {
                        event["yolo"] = true.into();
                    }
                    Ok(event)
                },
                principal,
                action,
                phase,
                proof,
            ),
            EventDetails::Job(details) => {
                let mut event = make_event();
                event["effective_mode"] = details.effective_mode.into();
                if details.yolo {
                    event["yolo"] = true.into();
                }
                event["job_id"] = details.job_id.into();
                event["argv_sha256"] = details.argv_sha256.into();
                event["cwd"] = details.cwd.to_string_lossy().into_owned().into();
                event["timeout_seconds"] = details.timeout_seconds.into();
                event["max_output_bytes"] = details.max_output_bytes.into();
                event["state"] = details.state.into();
                event["stdout_bytes"] = details.stdout_bytes.into();
                event["stderr_bytes"] = details.stderr_bytes.into();
                self.0.append(event)
            }
        }
    }
}

fn validate_principal(principal: &str) -> io::Result<()> {
    if principal.is_empty() || principal.len() > 128 || principal.chars().any(char::is_control) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid audit principal",
        ));
    }
    Ok(())
}

fn invalid_audit() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "invalid or changed audit location",
    )
}

fn same_inode(first: &Stat, second: &Stat) -> bool {
    (first.st_dev, first.st_ino) == (second.st_dev, second.st_ino)
}

fn check_directory(directory: impl AsFd) -> io::Result<()> {
    let metadata = fstat(directory)?;
    if metadata.st_mode & 0o7777 != 0o700 || metadata.st_uid != rustix::process::geteuid().as_raw()
    {
        return Err(invalid_audit());
    }
    Ok(())
}

fn check_file(metadata: &Stat) -> io::Result<()> {
    check_file_mode(metadata, 0o600)
}

fn check_file_mode(metadata: &Stat, mode: u32) -> io::Result<()> {
    if FileType::from_raw_mode(metadata.st_mode) != FileType::RegularFile
        || metadata.st_mode & 0o7777 != mode
        || metadata.st_uid != rustix::process::geteuid().as_raw()
        || metadata.st_nlink != 1
    {
        return Err(invalid_audit());
    }
    Ok(())
}
