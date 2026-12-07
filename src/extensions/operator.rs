//! Shared local operator extension API. All effects use existing owners.
use std::path::Path;

use serde_json::{Value, json};

use crate::http::operator::{PolicyFile, verify_approvals};

pub(super) const HELP: &str = "Unified commands (append --config PATH): list; package <plan|install|update|probe|approve|uninstall> ...; skill <plan|install|update|rollback|remove|purge|diff|diff-retained|read|enable|disable|grant|revoke|github-inspect|git-inspect|github-plan|git-plan|github-install|git-install|github-update|git-update|github-diff|git-diff|discard-stage|discard-purge> ...; native <plan|register|probe|approve|update|rollback|purge|discard-stage> ...; config <plan|import> ...; provider <status|probe|enable|disable|remove|grant|revoke> ...";

fn inventory(config: &Path) -> Result<Value, String> {
    let policy = PolicyFile::lock(config, false)?;
    if policy.pending_client()?.is_some() {
        return Err("Repeat the interrupted local operation before viewing inventory".into());
    }
    let settings = policy.snapshot()?;
    verify_approvals(&settings)?;
    let skills = settings
        .skills
        .as_ref()
        .map(|s| s.catalog())
        .transpose()?
        .unwrap_or_default();
    let providers = settings.upstreams.listing(None);
    Ok(json!({"skills":skills,"skills_configured":settings.skills.is_some(),"providers":providers}))
}

pub(crate) fn manage(config: &Path, params: &[&str]) -> Result<Value, String> {
    if rustix::process::geteuid().is_root() {
        return Err("Use the local unprivileged operator identity".into());
    }
    match params {
        ["list"] => inventory(config),
        ["package", "probe", id] => crate::upstream::admin::manage(config, &["probe-package", id]),
        ["package", "approve", id, hash] => {
            crate::upstream::admin::manage(config, &["approve-package", id, hash])
        }
        ["package", "uninstall", id, hash] => {
            crate::upstream::installer::locked_packages::uninstall(config, id, hash)
        }
        ["package", rest @ ..] => crate::upstream::installer::locked_packages::manage(config, rest),
        ["skill", "plan", source] => {
            super::snapshot::Snapshot::from_source(Path::new(source))?.preview()
        }
        ["skill", "inspect", source] => super::linux_inspect::inspect(Path::new(source)),
        [
            "skill",
            verb @ ("github-inspect" | "git-inspect"),
            repo,
            commit,
        ] => super::repository::Spec::new(
            if *verb == "github-inspect" {
                "github"
            } else {
                "git"
            },
            repo,
            commit,
        )?
        .inspect(),
        [
            "skill",
            verb @ ("github-plan" | "git-plan"),
            repo,
            commit,
            archive,
            folder,
        ] => super::repository::Spec::new(
            if *verb == "github-plan" {
                "github"
            } else {
                "git"
            },
            repo,
            commit,
        )?
        .snapshot(archive, folder)?
        .preview(),
        ["skill", rest @ ..] => match rest {
            ["install", _, _]
            | ["update", _, _, _]
            | ["rollback", _, _, _]
            | ["remove", _, _]
            | ["github-install" | "git-install", _, _, _, _, _]
            | ["github-update" | "git-update", _, _, _, _, _, _] => {
                super::lifecycle::manage(config, rest)
            }
            ["purge", _, _] | ["discard-stage" | "discard-purge", _] => {
                super::cleanup::manage(config, rest)
            }
            ["diff" | "diff-retained", _, _, _]
            | ["github-diff" | "git-diff", _, _, _, _, _, _] => {
                super::compatibility::diff(config, rest)
            }
            ["read", _]
            | ["read", _, _]
            | ["enable" | "disable", _]
            | ["grant" | "revoke", _, _] => crate::skills_cli::manage(config, rest),
            _ => Err(HELP.into()),
        },
        ["native", action, args @ ..] => {
            let verb = match (*action, args) {
                ("plan", [_]) => "native-plan",
                ("register", [_, _, _]) => "register-native",
                ("probe", [_]) => "probe-native",
                ("approve", [_, _]) => "approve-native",
                ("update", [_, _, _, _]) => "update-native",
                ("rollback", [_, _, _]) => "rollback-native",
                ("purge", [_, _]) => "purge-native",
                ("discard-stage", [_]) => "discard-native-stage",
                _ => return Err(HELP.into()),
            };
            let params = std::iter::once(verb)
                .chain(args.iter().copied())
                .collect::<Vec<_>>();
            crate::upstream::admin::extension_manage(config, &params)
        }
        ["config", action, args @ ..] => {
            let verb = match (*action, args) {
                ("plan", [_]) => "config-plan",
                ("import", [_, _, ..]) => "config-import",
                _ => return Err(HELP.into()),
            };
            let params = std::iter::once(verb)
                .chain(args.iter().copied())
                .collect::<Vec<_>>();
            crate::upstream::admin::extension_manage(config, &params)
        }
        ["provider", rest @ ..] => match rest {
            ["status" | "probe" | "enable" | "disable" | "remove", _]
            | ["grant" | "revoke", _, _, _] => crate::upstream::admin::manage(config, rest),
            _ => Err(HELP.into()),
        },
        _ => Err(HELP.into()),
    }
}
