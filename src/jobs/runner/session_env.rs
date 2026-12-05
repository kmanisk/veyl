//! Minimal Linux user-session environment for already-authorized native jobs.
//! Never import a login shell, an inherited bus address, or arbitrary variables.

use std::fs;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::Command;

fn session_bus(runtime: &Path, uid: u32) -> Option<PathBuf> {
    // An absent or unsuitable session is normal for headless users. Keep the
    // sanitized environment in that case rather than guessing a bus address.
    if uid == 0 || runtime.canonicalize().ok()?.as_path() != runtime {
        return None;
    }
    let directory = fs::symlink_metadata(runtime).ok()?;
    if !directory.is_dir() || directory.uid() != uid || directory.mode() & 0o777 != 0o700 {
        return None;
    }
    let bus = runtime.join("bus");
    let socket = fs::symlink_metadata(&bus).ok()?;
    if !socket.file_type().is_socket() || socket.uid() != uid {
        return None;
    }
    Some(bus)
}

pub(super) fn configure(command: &mut Command) {
    let uid = rustix::process::getuid();
    if uid != rustix::process::geteuid() || uid.is_root() {
        return;
    }
    let runtime = PathBuf::from(format!("/run/user/{}", uid.as_raw()));
    if let Some(bus) = session_bus(&runtime, uid.as_raw()) {
        command.env("XDG_RUNTIME_DIR", &runtime).env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", bus.display()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::os::unix::net::UnixListener;

    #[test]
    fn requires_private_owned_directory_and_real_owned_socket() {
        let uid = rustix::process::getuid().as_raw();
        if uid == 0 {
            assert!(session_bus(Path::new("/run/user/0"), uid).is_none());
            return;
        }
        let mut nonce = [0_u8; 8];
        getrandom::fill(&mut nonce).unwrap();
        let path = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("v-{:016x}", u64::from_ne_bytes(nonce)));
        fs::create_dir(&path).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
        let _cleanup = Cleanup(path.clone());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        let runtime = path.join("r");
        fs::create_dir(&runtime).unwrap();
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(session_bus(&runtime, uid).is_none());
        let bus = runtime.join("bus");
        fs::write(&bus, b"not a socket").unwrap();
        assert!(session_bus(&runtime, uid).is_none());
        fs::remove_file(&bus).unwrap();
        let listener = UnixListener::bind(&bus).unwrap();
        assert_eq!(session_bus(&runtime, uid), Some(bus.clone()));
        assert!(session_bus(&runtime, uid.wrapping_add(1)).is_none());
        assert!(session_bus(&runtime, 0).is_none());
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(session_bus(&runtime, uid).is_none());
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
        let alias = path.join("alias");
        symlink(&runtime, &alias).unwrap();
        assert!(session_bus(&alias, uid).is_none());
        drop(listener);
        fs::rename(&bus, runtime.join("real-bus")).unwrap();
        symlink(runtime.join("real-bus"), &bus).unwrap();
        assert!(session_bus(&runtime, uid).is_none());
    }
}
