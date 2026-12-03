# AGY — final Phase 4 independent acceptance

**Historical handoff.** The owner assigned final Phase 4 acceptance to Codex.
The final verdict and frozen-browser disposition are recorded in
[PHASE4_DEPLOYMENT.md](PHASE4_DEPLOYMENT.md). The instructions below preserve
the original review scope and replay procedure.

Status: BridgeDev local functional verification COMPLETE; independent AGY acceptance pending. Owner asked to finish the local Phase 4 checkpoint, then hand it to AGY. No production authorization or historical-test waiver is implied.

## Corrective replay

Codex verified the locked inputs and all seven evidence records. The local
corrective browser test passed and a no-reload control failed at the intended
assertion with launcher exit 1. Use the corrected launcher with fresh paths:

```sh
python3 -B ../phase4-deployment/run_browser_corrective_contract.py ../phase4-deployment/agy-corrective-browser
python3 -B ../phase4-deployment/run_browser_corrective_contract.py ../phase4-deployment/agy-no-reload --skip-reload
```

Expect exits 0 and 1 respectively. The new replay requires a fresh document
after reload and exact eligible names for both clients. See the corrective
review in [PHASE4_DEPLOYMENT.md](PHASE4_DEPLOYMENT.md) for the proposed
disposition of the frozen assertions. AGY must independently decide it.
The original reviewer reproduction instructions and frozen inputs follow.

## Exact review input

- Candidate: `/home/onyx/.local/share/veyl-development/candidates/cos-project-checkpoints/source`, base HEAD `d710e4e07739f1829420e1af0759c4245af293bc`, intentionally uncommitted accepted checkpoint. HEAD alone does not identify the candidate.
- Accepted Phase 3 snapshot: `/home/onyx/.local/share/veyl-development/candidates/cos-project-checkpoints/phase3-accepted-lock/` (359 source files, `SOURCE-SHA256SUMS` SHA256 `930003ec1be979a6e8a2e25d85009218d0d10c11501bff69e340ac4f2a614f58`). Source tree and artifacts verified, not filesystem-immutable. Use these exact bytes; do not treat a fresh checkout of base HEAD as the tested candidate.
- Release SHA256 `25adc38e387fff1bbd9ba9a369eccddf05212111c4174e6b7a7dbd72168c718c`.
- Hooks SHA256 `f192b525da60bfa89f20d5d68ebb15328c012cf2052b29600b80d32d2784b52e`.
- Complete local receipt `../phase4-deployment/phase4-final-local-receipt.json` and read-only verifier `../phase4-deployment/verify_final_phase4.py` (mx75dvd5-j5yk7g exit0). Verifier rechecked trusted pin registries, manifests, all four artifact hashes, both guest logs and per-case exit markers, all 19 staged inputs, original Debian and Node image hashes, both QCOW2 disk integrity checks, six browser receipts and 48 evidence-file identities. Reproduce from candidate source using `python3 -B ../phase4-deployment/verify_final_phase4.py`; compare printed report with preserved receipt (documentation additions may change its docs-only field). Do not overwrite the receipt or reuse previous test output as a fresh pass.

## Acceptance scope

Read current AGENTS.md, STATUS.md, HANDOFF.md, SPEC.md, AGENT_RULES.md, COS_PHASE2_FINAL_DISPOSITION.md (seven deferred gates), COS_PHASE3_DESIGN.md, PHASE4_DEPLOYMENT.md, PREVIEW.md. Bootstrap agent-context system/project and relevant Rust skills. Inspect live Git state; preserve every unrelated edit. Review exact locked source; any rebuilt artifact must have separate provenance, not silently substitute it for the tested ELF.

1. Independently review and reproduce the six deployment cases from `/mnt/Games/VirtualMachines/veyl-phase4/`. The first guest log records 6/6 RED; second guest log records 6/6 PASS with zero skips. Validate the actual success markers, not QEMU exit0 alone. Cases: real managed Tailscale lifecycle, real systemd preflight, single-binary upgrade (all four markers), schema4 forward service recovery, live REA/Rust Anything download/install/call, live Sequential Thinking download/install/grant/call. Check exact frozen scripts/legacy artifacts, real manager/cgroup/namespace, no synthetic replacement or skipped case.
2. Independently validate the guest corrections: private test-unit UMask=0077, supported Node24.22.1 instead of Node20, genuine vendor tailscaled copied byte-identically from /usr/sbin to root-owned /usr/bin/tailscaled to reproduce Arch-style contract. Initial file mode cause is inferred, not directly recovered. Native Debian path compatibility is NOT certified. Verify no grants/security guards changed. HTTPS and vendor-published cloud/Node checksums are not independent detached signature verification.
3. Reproduce browser with real sandboxed Brave in private offline namespace. Exact frozen test (f9e3957f51c083f5cf7cf2dda83fbc7dd6d0654d38d8b3f12e20b3af4652ff1c) must remain untouched and its RED preserved. Four separate current-contract runs passed; use fresh output names with `frozen_browser.py` and `run_browser_primary_contract.py` (copy the launcher, change only new output destinations; never change frozen assertions). Independently establish whether readiness predicate `!document.querySelector('#dashboard')?.hidden` permits premature success, and distinguish that from proven actual timing cause. Verify all original marketplace/Install assertions, exact 99-tool identities, both primary YOLO and secondary Standard 93 eligible bulk selections with six explicit exclusions, cancelled save/config immutability, server controls, actual reload, no JS exception. Historical 84/78 cardinality is incompatible with current 99/93; provide explicit disposition of each obsolete assertion and surviving invariant. Do not certify literal 7/7 frozen success.
4. Verify review scope and final artifact promotion prerequisites, including the four previously fixed integration issues and Phase3 provenance as appropriate. No full rebuild just to repeat existing identical-ELF evidence. If a genuine defect is found, preserve RED, identify minimal repair and affected gates; return it to BridgeDev for correction or a separately authorized isolated corrective checkpoint. No production-source edits in this independent acceptance pass.

## Safe reproduction

All VM files must remain under /mnt/Games/VirtualMachines/veyl-phase4/ (operator's authorized disposable VM area). Reuse the verified base image only as read-only backing; make new uniquely named overlays and seed images. Do not boot/write original disks directly or overwrite logs, payload or checksums. The existing guest-bootstrap.sh and guest-recheck.sh are first-run scripts, not idempotent repeat launchers; construct a separate runner for any repeat. If recreating from the original base image, reproduce the supported runtime, Arch-path vendor daemon and private unit permissions before testing; if using a fresh overlay backed by disk-recheck.qcow2, verify prerequisites and only run new fixtures (skip repeated package/divert/path setup, not the tests). Retain both original guest logs and all 19 payload pins. Use QEMU/KVM 2 vCPU, 3 GiB, 20 GiB thin disk, restricted guest-only fixed public HTTPS forwarding for reviewed provider downloads; no host mounts, GPU passthrough, host service/bus, credentials, LAN routes or tailnet login. No host installs, privileged host operations or permission bypass. Check mount/storage, active jobs and existing VM state first; cleanly power off owned test guest, verify no remaining processes. No need to change existing VMs or start production services.

## Deliverable

Return AGY PASS/PARTIAL/BLOCKED with exact ELF/source manifest identities, raw per-case outputs/counts/skips, independent observations, defects and limitations, explicit disposition of the historical browser assertion and whether current surviving contract is accepted. A literal historical RED remains RED even when its current-contract replacement is accepted. Record any remaining deployment prerequisites and scope gaps. Phase 5 optimization remains deferred to the owner's separate instruction; no memory optimization here. No commit, push, merge, release, install, version bump, production restart or promotion. Final local receipt is not independent acceptance. BridgeDev will double-check the AGY report before Phase 4 closure.
