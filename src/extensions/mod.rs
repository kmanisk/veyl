//! Initial operator CLI: inert local-source discovery only.
mod cleanup;
mod compatibility;
mod lifecycle;
mod linux_inspect;
pub(crate) mod metadata;
pub(crate) mod operator;
mod repository;
mod snapshot;

use std::ffi::OsString;
use std::path::Path;

const HELP: &str = "usage: veyl extensions inspect PATH | plan FOLDER | install FOLDER SHA256 --config PATH | update FOLDER OLD_SHA256 NEW_SHA256 --config PATH | rollback NAME OLD_SHA256 RETAINED_SHA256 --config PATH | remove NAME SHA256 --config PATH\nRepository commands: github-inspect|git-inspect REPO COMMIT; github-plan|git-plan REPO COMMIT ARCHIVE_SHA256 FOLDER; github-install|git-install REPO COMMIT ARCHIVE_SHA256 FOLDER SHA256 --config PATH; github-update|git-update REPO COMMIT ARCHIVE_SHA256 FOLDER OLD_SHA256 NEW_SHA256 --config PATH.\nCleanup: purge NAME SHA256 | discard-stage SHA256 | discard-purge SHA256 (all require --config PATH).\nReview: diff NAME OLD_SHA256 FOLDER | diff-retained NAME OLD_SHA256 NEW_SHA256 | github-diff|git-diff NAME OLD_SHA256 REPO COMMIT ARCHIVE_SHA256 FOLDER. Compatibility: downgrade-plan | downgrade SHA256 | restore-policy SHA256 (all require --config PATH).\nManaged skills are initially disabled; review the exact plan digest before activation.";

pub(crate) fn run(args: &[OsString]) -> Result<(), String> {
    if args == ["--help"] {
        println!("{HELP}\n{}", operator::HELP);
        return Ok(());
    }
    match args {
        [verb, path] if verb == "inspect" => {
            let value = linux_inspect::inspect(Path::new(path))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&value).map_err(|_| "Cannot encode preview")?
            );
            Ok(())
        }
        [verb, path] if verb == "plan" => {
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &snapshot::Snapshot::from_source(Path::new(path))?.preview()?
                )
                .map_err(|_| "Cannot encode plan")?
            );
            Ok(())
        }
        [verb, repo, commit] if verb == "github-inspect" || verb == "git-inspect" => {
            let kind = if verb == "github-inspect" {
                "github"
            } else {
                "git"
            };
            let spec = repository::Spec::new(
                kind,
                repo.to_str().ok_or(HELP)?,
                commit.to_str().ok_or(HELP)?,
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(&spec.inspect()?)
                    .map_err(|_| "Cannot encode repository preview")?
            );
            Ok(())
        }
        [verb, repo, commit, archive, folder] if verb == "github-plan" || verb == "git-plan" => {
            let kind = if verb == "github-plan" {
                "github"
            } else {
                "git"
            };
            let spec = repository::Spec::new(
                kind,
                repo.to_str().ok_or(HELP)?,
                commit.to_str().ok_or(HELP)?,
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &spec
                        .snapshot(archive.to_str().ok_or(HELP)?, folder.to_str().ok_or(HELP)?)?
                        .preview()?
                )
                .map_err(|_| "Cannot encode plan")?
            );
            Ok(())
        }
        [params @ .., flag, config] if flag == "--config" => {
            let params = params
                .iter()
                .map(|s| s.to_str().ok_or(HELP))
                .collect::<Result<Vec<_>, _>>()?;
            let value = if matches!(params.first(), Some(&("list" | "skill" | "native" | "config" | "provider" | "package"))) {
                operator::manage(Path::new(config), &params)?
            } else if matches!(
                params.first(),
                Some(&("diff" | "diff-retained" | "github-diff" | "git-diff"))
            ) {
                compatibility::diff(Path::new(config), &params)?
            } else if matches!(
                params.first(),
                Some(&("downgrade-plan" | "downgrade" | "restore-policy"))
            ) {
                compatibility::migration(Path::new(config), &params)?
            } else if matches!(
                params.first(),
                Some(&("purge" | "discard-stage" | "discard-purge"))
            ) {
                cleanup::manage(Path::new(config), &params)?
            } else {
                lifecycle::manage(Path::new(config), &params)?
            };
            println!("{value}");
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

pub(crate) use lifecycle::{managed_map, managed_read};
