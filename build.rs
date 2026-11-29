fn main() {
    // Guarded builds share a Cargo target across worktrees. Bind package
    // rebuilds to the actual source snapshot, not a sibling's depfile mtime.
    println!("cargo:rerun-if-env-changed=VEYL_GUARDED_SOURCE");
    println!("cargo:rerun-if-changed=build.rs");
    if let Ok(fingerprint) = std::env::var("VEYL_GUARDED_SOURCE") {
        println!("cargo:rustc-env=VEYL_GUARDED_SOURCE={fingerprint}");
    }
}
