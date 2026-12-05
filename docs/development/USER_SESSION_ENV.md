# Shell-independent native user-session environment

Parent: installed 1.0.0 gateway/helper 80f03268e6118a56341aba713ef3b0763b5fbf79b98516b30f5b4c236fa9dea3. Isolated copied source from yolo-host-authority, original build inputs verified. Canonical main and production unchanged.

Root cause: detached runner clears the environment and previously supplies only PATH, LC_ALL and native HOME. systemctl --user fails with missing DBUS_SESSION_BUS_ADDRESS and XDG_RUNTIME_DIR. Reproduced through a disposable authenticated OAuth gateway with direct printenv, sh, bash and fish. Baseline process mx9zcksc-jb5h0m returned exit 1 with four intended assertion failures. zsh is not installed.

Fix: only existing non-isolated native YOLO branch derives /run/user/<real UID>, requires matching effective UID, canonical non-symlink directory owned by UID with permissions 0700, and a real socket named bus owned by UID. Set only XDG_RUNTIME_DIR and DBUS_SESSION_BUS_ADDRESS on the child Command. No shell-specific startup or arbitrary environment import. Missing/invalid session retains sanitized environment. Standard sandbox, root helper, admission, kernel restrictions, and audit policy remain unchanged. Socket validation is a best-effort availability check, not a new privilege boundary.

Regression: unit test verifies absent socket, regular file, real socket, incorrect UID, root, nonprivate directory, symlink directory/socket. Initial test fixture exceeded Unix socket path limit (mx9z9ijt-l1or4e exit 101); shortened its scratch name and retained failure evidence. Real authenticated integration probe ../session_env_integration.py checks direct environment, read-only systemctl --user under available shells and Standard denial. No host service is modified by the test.

Skills loaded: rust-engineering, domain-routing, rust-hardening, rust-testing. No new dependencies or build configuration changes. Native guarded release test/Clippy/build/integration pipeline mx9zcv88-0hnu6z. Verify exit status before claiming success. Exact new candidate approval required before transactional local installation and helper synchronization; no automatic publication.
