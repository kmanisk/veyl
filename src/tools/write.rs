//! Bounded UTF-8 writes and same-directory atomic publication.

use std::fmt::Write as _;
use std::fs::File;
use std::io::Write as _;

use mcp_gateway::security::audit::StageProof;
use rustix::fd::{AsRawFd, OwnedFd};
use rustix::fs::{self, AtFlags, Gid, Mode, OFlags, RenameFlags, Stat, Uid};
use rustix::io::Errno;

use super::filesystem::{
    MAX_TEXT_BYTES, MutationError, MutationRoot, Target, read_text, same_inode,
};
use MutationError::{Rejected, Uncertain};

pub(super) type RecordStage<'a> =
    dyn FnMut(&StageProof, Option<(&File, &Stat)>, &str) -> Result<(), MutationError> + 'a;

pub(super) fn write_file(
    root: &MutationRoot,
    path: &str,
    content: &str,
    overwrite: bool,
    record_stage: &mut RecordStage<'_>,
) -> Result<(), MutationError> {
    check_size(content)?;
    let target = root.target(path)?;
    match target.metadata()? {
        Some(_) if !overwrite => Err(Rejected("File already exists; overwrite was not requested")),
        Some(stat) => {
            let file = target.open_existing(&stat)?;
            read_text(&file, &stat)?;
            publish(&target, Some((&file, &stat)), content, record_stage)
        }
        None => publish(&target, None, content, record_stage),
    }
}

pub(super) fn check_size(content: &str) -> Result<(), MutationError> {
    if content.len() > MAX_TEXT_BYTES {
        return Err(Rejected("Content exceeds the 65536-byte limit"));
    }
    Ok(())
}

pub(super) fn publish(
    target: &Target<'_>,
    original: Option<(&File, &Stat)>,
    content: &str,
    record_stage: &mut RecordStage<'_>,
) -> Result<(), MutationError> {
    publish_with_permissions(target, original, content, None, record_stage)
}

/// Recreate a checkpointed deleted file with the original plain Unix
/// permissions. The absent-target NOREPLACE publication remains mandatory.
pub(super) fn publish_with_permissions(
    target: &Target<'_>,
    original: Option<(&File, &Stat)>,
    content: &str,
    creation_permissions: Option<(u32, u32, u32)>,
    record_stage: &mut RecordStage<'_>,
) -> Result<(), MutationError> {
    if creation_permissions.is_some_and(|(uid, _, mode)| {
        original.is_some() || uid != rustix::process::geteuid().as_raw() || mode & !0o777 != 0
    }) {
        return Err(Rejected("Invalid checkpoint creation permissions"));
    }
    check_size(content)?;
    if let Some((file, metadata)) = original {
        target.check_write_access(file)?;
        if metadata.st_mode & 0o7000 != 0 {
            return Err(Rejected("Target has special permission bits"));
        }
        // Replacing an extended ACL with ordinary mode bits can widen access.
        match fs::fgetxattr_query(file, "system.posix_acl_access") {
            Err(Errno::NODATA | Errno::NOTSUP) => {}
            Ok(_) => return Err(Rejected("Target has an extended access ACL")),
            Err(_) => return Err(Rejected("Cannot inspect target access permissions")),
        }
    }
    let expected = original.map(|(_, stat)| stat);
    target.check_directory()?;
    target.check_target(expected)?;
    let mut staged = StagedFile::create(&target.directory)?;
    if creation_permissions.is_some() {
        staged.write_with_permissions(content, expected, creation_permissions)?;
    } else {
        staged.write(content, expected)?;
    }
    let proof = target.stage_proof(&staged.name, &staged.file)?;
    record_stage(&proof, original, content)?;
    commit_stage(target, expected, staged, &proof, false)
}

/// Project checkpoint restores only. The source is a verified signed range;
/// callers must have validated the owner, current guard and xattrs. No
/// whole-file allocation and no text TimeShift callback.
pub(super) fn publish_streamed(
    target: &Target<'_>,
    original: Option<(&File, &Stat)>,
    permissions: (u32, u32, u32),
    times: &fs::Timestamps,
    write_bytes: &mut dyn FnMut(&mut File) -> Result<(), MutationError>,
    record_stage: &mut RecordStage<'_>,
) -> Result<(), MutationError> {
    if permissions.0 != rustix::process::geteuid().as_raw() || permissions.2 & !0o777 != 0 {
        return Err(Rejected("Invalid checkpoint permissions"));
    }
    if let Some((file, stat)) = original {
        target.check_write_access(file)?;
        if stat.st_uid != permissions.0
            || stat.st_gid != permissions.1
            || stat.st_mode & 0o7000 != 0
        {
            return Err(Rejected("Checkpoint ownership changed"));
        }
    }
    let expected = original.map(|(_, stat)| stat);
    target.check_directory()?;
    target.check_target(expected)?;
    let mut staged = StagedFile::create(&target.directory)?;
    write_bytes(&mut staged.file)?;
    staged.finish_metadata(Some(permissions), Some(times))?;
    let metadata =
        fs::fstat(&staged.file).map_err(|_| Rejected("Cannot verify restored metadata"))?;
    if (metadata.st_uid, metadata.st_gid, metadata.st_mode & 0o777) != permissions
        || metadata.st_atime != times.last_access.tv_sec
        || metadata.st_atime_nsec as i64 != times.last_access.tv_nsec
        || metadata.st_mtime != times.last_modification.tv_sec
        || metadata.st_mtime_nsec as i64 != times.last_modification.tv_nsec
    {
        return Err(Rejected(
            "Filesystem cannot preserve exact checkpoint metadata",
        ));
    }
    let proof = target.stage_proof(&staged.name, &staged.file)?;
    // This callback only journals stage identity in project checkpoint calls.
    record_stage(&proof, original, "")?;
    commit_stage(target, expected, staged, &proof, false)
}

/// Publish validated binary export bytes with the same audited stage identity
/// and no-replace/overwrite snapshot checks as ordinary writes.
pub(super) fn publish_image(
    root: &MutationRoot,path:&str,bytes:&[u8],overwrite:bool,record_stage:&mut RecordStage<'_>
)->Result<(),MutationError>{
    let target=root.target(path)?;
    let original=target.metadata()?;
    if original.is_some()&&!overwrite{return Err(Rejected("File already exists; overwrite was not requested"));}
    let file=original.as_ref().map(|s|target.open_existing(s)).transpose()?;
    if let Some((file,stat))=file.as_ref().zip(original.as_ref()){
        target.check_write_access(file)?;
        if stat.st_nlink!=1||stat.st_mode&0o7000!=0{return Err(Rejected("Export target permissions or link count denied"));}
        match fs::fgetxattr_query(file,"system.posix_acl_access"){
            Err(Errno::NODATA|Errno::NOTSUP)=>{},
            _=>return Err(Rejected("Export target access ACL denied")),
        }
    }
    target.check_directory()?;
    target.check_target(original.as_ref())?;
    let mut staged=StagedFile::create(&target.directory)?;
    staged.file.write_all(bytes).map_err(|_|Rejected("Cannot write image stage"))?;
    staged.finish_metadata(original.as_ref().map(|s|(s.st_uid,s.st_gid,s.st_mode&0o777)),None)?;
    #[cfg(feature="test-hooks")]
    crash_image_at("after_stage");
    let proof=target.stage_proof(&staged.name,&staged.file)?;
    record_stage(&proof,file.as_ref().zip(original.as_ref()),"")?;
    commit_stage(&target,original.as_ref(),staged,&proof,true)
}
#[cfg(feature="test-hooks")]
fn crash_image_at(point:&str){
    if std::env::var("VEYL_TEST_IMAGE_EXPORT_CRASH").as_deref()==Ok(point){
        let _=rustix::process::kill_process(rustix::process::getpid(),rustix::process::Signal::KILL);
    }
}

fn commit_stage(
    target: &Target<'_>,
    expected: Option<&Stat>,
    mut staged: StagedFile<'_>,
    proof: &StageProof,
    _image: bool,
) -> Result<(), MutationError> {
    staged.link()?;
    fs::fsync(&target.directory).map_err(|_| Rejected("Cannot sync staging directory"))?;

    #[cfg(feature = "test-hooks")]
    if _image { crash_image_at("after_link"); }
    #[cfg(feature = "test-hooks")]
    pause_before_rename();

    target.check_directory()?;
    target.check_target(expected)?;
    if !staged.still_named() || !target.matches_stage(proof) {
        return Err(Rejected("Staged file changed during the operation"));
    }

    let flags = if expected.is_some() {
        RenameFlags::empty()
    } else {
        RenameFlags::NOREPLACE
    };
    fs::renameat_with(
        &target.directory,
        staged.name.as_str(),
        &target.directory,
        target.name,
        flags,
    )
    .map_err(|_| Rejected("Cannot atomically publish file"))?;
    staged.published = true;
    #[cfg(feature = "test-hooks")]
    if _image { crash_image_at("after_rename"); }

    fs::fsync(&target.directory).map_err(|_| Uncertain)?;
    #[cfg(feature = "test-hooks")]
    if _image { crash_image_at("after_publish"); }
    target.check_directory().map_err(|_| Uncertain)?;
    let actual = target.metadata().map_err(|_| Uncertain)?.ok_or(Uncertain)?;
    let written = fs::fstat(&staged.file).map_err(|_| Uncertain)?;
    if !same_inode(&actual, &written) {
        return Err(Uncertain);
    }
    Ok(())
}

#[cfg(feature = "test-hooks")]
fn pause_before_rename() {
    use std::fs::OpenOptions;
    use std::os::unix::fs::OpenOptionsExt;
    use std::time::Duration;

    if let Some(marker) = std::env::var_os("MCP_TEST_AUDIT_PRE_RENAME_HOOK") {
        let result = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(marker)
            .and_then(|mut file| {
                file.write_all(b"ready")?;
                file.sync_all()
            });
        if result.is_err() {
            eprintln!("test-hooks: could not publish the pre-rename marker");
            return;
        }
    } else if !std::env::var_os("MCP_TEST_PRE_RENAME_PAUSE").is_some_and(|value| value == "1") {
        // The pinned audit oracle uses this switch and watches the stage itself.
        return;
    }

    std::thread::sleep(Duration::from_secs(30));
    eprintln!("test-hooks: pre-rename wait expired; resuming publication");
}

struct StagedFile<'a> {
    directory: &'a OwnedFd,
    name: String,
    file: File,
    linked: bool,
    published: bool,
}

impl<'a> StagedFile<'a> {
    fn create(directory: &'a OwnedFd) -> Result<Self, MutationError> {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes).map_err(|_| Rejected("Cannot allocate staging filename"))?;
        let mut name = String::from(".mcp-stage-");
        for byte in bytes {
            write!(&mut name, "{byte:02x}").expect("writing to String");
        }
        let file = fs::openat(
            directory,
            ".",
            OFlags::TMPFILE | OFlags::WRONLY | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(|_| Rejected("Cannot create staging file"))?;
        Ok(Self {
            directory,
            name,
            file: file.into(),
            linked: false,
            published: false,
        })
    }

    fn link(&mut self) -> Result<(), MutationError> {
        // The pinned descriptor names the anonymous inode. The stage becomes
        // visible only after the exact intent is committed.
        let source = format!("/proc/self/fd/{}", self.file.as_raw_fd());
        fs::linkat(
            fs::CWD,
            source,
            self.directory,
            self.name.as_str(),
            AtFlags::SYMLINK_FOLLOW,
        )
        .map_err(|_| Rejected("Cannot publish staging name"))?;
        self.linked = true;
        Ok(())
    }

    fn write(&mut self, content: &str, original: Option<&Stat>) -> Result<(), MutationError> {
        self.write_with_permissions(content, original, None)
    }

    fn write_with_permissions(
        &mut self,
        content: &str,
        original: Option<&Stat>,
        creation: Option<(u32, u32, u32)>,
    ) -> Result<(), MutationError> {
        self.file
            .write_all(content.as_bytes())
            .map_err(|_| Rejected("Cannot write staging file"))?;
        let permissions = original
            .map(|st| (st.st_uid, st.st_gid, st.st_mode & 0o777))
            .or(creation);
        self.finish_metadata(permissions, None)
    }

    fn finish_metadata(
        &self,
        permissions: Option<(u32, u32, u32)>,
        times: Option<&fs::Timestamps>,
    ) -> Result<(), MutationError> {
        if let Some((uid, gid, _)) = permissions {
            let staged =
                fs::fstat(&self.file).map_err(|_| Rejected("Cannot inspect staging file"))?;
            if (staged.st_uid, staged.st_gid) != (uid, gid) {
                fs::fchown(
                    &self.file,
                    Some(Uid::from_raw(uid)),
                    Some(Gid::from_raw(gid)),
                )
                .map_err(|_| Rejected("Cannot preserve target ownership"))?;
            }
        }
        // Clear any ACL inherited from the parent before applying the mode.
        match fs::fremovexattr(&self.file, "system.posix_acl_access") {
            Ok(()) | Err(Errno::NODATA | Errno::NOTSUP) => {}
            Err(_) => return Err(Rejected("Cannot set staging access permissions")),
        }
        let mode = permissions.map_or(Mode::RUSR | Mode::WUSR, |(_, _, mode)| {
            Mode::from_raw_mode(mode)
        });
        fs::fchmod(&self.file, mode).map_err(|_| Rejected("Cannot set staging permissions"))?;
        if let Some(times) = times {
            fs::futimens(&self.file, times)
                .map_err(|_| Rejected("Cannot restore checkpoint timestamps"))?;
        }
        self.file
            .sync_all()
            .map_err(|_| Rejected("Cannot sync staging file"))
    }

    fn still_named(&self) -> bool {
        match (
            fs::fstat(&self.file),
            fs::statat(
                self.directory,
                self.name.as_str(),
                AtFlags::SYMLINK_NOFOLLOW,
            ),
        ) {
            (Ok(opened), Ok(named)) => same_inode(&opened, &named) && opened.st_nlink == 1,
            _ => false,
        }
    }
}

impl Drop for StagedFile<'_> {
    fn drop(&mut self) {
        if self.linked && !self.published && self.still_named() {
            let _ = fs::unlinkat(self.directory, self.name.as_str(), AtFlags::empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn publication_rejects_a_changed_target_snapshot() {
        let mut nonce = [0_u8; 16];
        getrandom::fill(&mut nonce).unwrap();
        let path =
            std::env::temp_dir().join(format!("mcp-snapshot-{:032x}", u128::from_ne_bytes(nonce)));
        fs::create_dir(&path).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _fixture = Cleanup(path.clone());
        let file = path.join("target");
        fs::write(&file, "original").unwrap();
        let root = MutationRoot::open(&path).unwrap();
        let target = root.target("target").unwrap();
        let snapshot = target.metadata().unwrap().unwrap();
        let opened = target.open_existing(&snapshot).unwrap();
        fs::write(&file, "changed elsewhere").unwrap();

        let reply = publish(
            &target,
            Some((&opened, &snapshot)),
            "stale result",
            &mut |_, _, _| Ok(()),
        );
        assert_eq!(reply, Err(Rejected("Target changed during the operation")));
        assert_eq!(fs::read_to_string(&file).unwrap(), "changed elsewhere");
        assert_eq!(fs::read_dir(&path).unwrap().count(), 1);
    }

    #[test]
    fn a_crashed_stage_is_removed_only_with_verified_ownership_and_an_idle_parent() {
        use mcp_gateway::security::audit::{AuditAction, AuditPhase, AuditSink};
        use std::os::unix::fs::DirBuilderExt;
        use std::process::Command;

        const CRASH_FIXTURE: &str = "MCP_TEST_AUDIT_CRASH_FIXTURE";
        if let Some(base) = std::env::var_os(CRASH_FIXTURE) {
            let base = std::path::PathBuf::from(base);
            let sink = AuditSink::open(&base.join("audit/events.jsonl")).unwrap();
            let root = MutationRoot::open(&base.join("workspace")).unwrap();
            let target = root.target("file").unwrap();
            let mut staged = StagedFile::create(&target.directory).unwrap();
            staged.write("partial operation", None).unwrap();
            let proof = target.stage_proof(&staged.name, &staged.file).unwrap();
            sink.record_stage(
                "fixture",
                AuditAction::WriteFile,
                AuditPhase::Intent,
                1,
                &proof,
            )
            .unwrap();
            staged.link().unwrap();
            rustix::fs::fsync(&target.directory).unwrap();
            std::process::exit(73);
        }

        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let base = std::env::temp_dir().join(format!(
            "mcp-stage-recovery-{:032x}",
            u128::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&base).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(base.clone());
        fs::DirBuilder::new()
            .mode(0o700)
            .create(base.join("audit"))
            .unwrap();
        let workspace = base.join("workspace");
        fs::create_dir(&workspace).unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tools::write::tests::a_crashed_stage_is_removed_only_with_verified_ownership_and_an_idle_parent"])
            .env(CRASH_FIXTURE, &base)
            .output().unwrap();
        assert_eq!(status.status.code(), Some(73), "{status:?}");

        let sink = AuditSink::open(&base.join("audit/events.jsonl")).unwrap();
        let [(principal, proof)] = &sink.pending_stages().unwrap()[..] else {
            panic!("one verified stage expected")
        };
        let staged = workspace.join(&proof.name);
        let foreign = workspace.join(".mcp-stage-99999999999999999999999999999999");
        fs::write(&foreign, "foreign").unwrap();
        let root = MutationRoot::open(&workspace).unwrap();
        let held_parent = root.target("held").unwrap();
        let record =
            |phase| sink.record_stage(principal, AuditAction::StageCleanup, phase, 2, proof);
        root.recover_stage(proof, false, record).unwrap();
        assert!(staged.exists());
        drop(held_parent);
        root.recover_stage(proof, false, record).unwrap();
        assert!(!staged.exists());
        assert_eq!(fs::read_to_string(foreign).unwrap(), "foreign");
        assert!(!workspace.join("file").exists());
        assert!(sink.pending_stages().unwrap().is_empty());
    }
}
