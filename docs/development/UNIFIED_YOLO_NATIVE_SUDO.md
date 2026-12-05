# Unified YOLO: native OS sudo (candidate)

Operator requirement: local selection of YOLO is sufficient to authorize native
commands and sudo under the host's existing OS policy. No Veyl job-by-job
confirmation is required once this deployment capability is explicitly enabled.

## Deployment boundary

The revised v1.1.0 candidate retains gateway NoNewPrivileges and Standard
sandboxing. A locally configured gateway environment variable,
`VEYL_YOLO_NATIVE_SUDO=1`, enables host-user transient-service launches only
for authenticated native YOLO admissions. The host user manager creates the
worker under its normal user namespace and OS policy; the signed receipt,
same-inode inherited lease, native/OAuth policy guard, cgroup identity, audit
binding and resource limits are checked before the command is spawned.
There is no new persistent root service, password store, or sudoers entry.

For already installed versions this capability must be explicitly enabled
locally during deployment, rather than silently expanding existing YOLO grants.
Once enrolled, there are still only two user-facing execution modes, Standard
and YOLO. On systemd installations the operator can configure the user service
with an Environment setting for this capability. This is not a per-command
approval. An OS that requires a sudo password still enforces its own policy;
Veyl does not supply or bypass that password.

Native commands can use `sudo -n` in argv or shell commands. The existing
`privileged: true` explicit argv form becomes a noninteractive sudo invocation
when native sudo is configured. The attended helper is retained for existing
deployments that have not opted into the new authority. Standard cannot use
that form and retains NoNewPrivileges and the original sandbox.

## Trust and verification

Native YOLO with an unrestricted passwordless sudo policy is root-equivalent
trust. It is not a security sandbox against the authorized client. Arbitrary
root code can change the host, including its own supervision or audit state.
Do not claim that a user manager can forcibly terminate arbitrary hostile root
descendants. Cooperative job cancellation, downgrade, timeout, receipt
recovery, performance and Standard negative controls must be verified before
promoting this candidate. Stop and report failures rather than weakening tests.
Existing release artifacts and production services remain unchanged during
qualification.
