//! Tool registration and scoped filesystem mutation.

#[cfg(target_os = "linux")]
pub(crate) mod extensions;
#[cfg(target_os = "linux")]
mod filesystem;
#[cfg(target_os = "linux")]
pub(crate) mod cos_read;
#[cfg(target_os = "linux")]
pub(crate) mod cos_patch;
#[cfg(target_os = "linux")]
pub(crate) mod image_view;
#[cfg(target_os = "linux")]
pub(crate) mod image_export;
#[cfg(target_os = "linux")]
pub(crate) mod git;
pub(crate) mod mutation;
#[cfg(target_os = "linux")]
mod patch;
pub(crate) mod registry;
#[cfg(target_os = "linux")]
mod write;
#[cfg(target_os = "linux")]
pub(crate) mod ssh_mutation;
#[cfg(target_os = "linux")]
mod timeshift;
#[cfg(target_os = "linux")]
pub(crate) use timeshift::provider_sessions;

#[cfg(target_os = "linux")]
pub(crate) use filesystem::MutationRoot;
