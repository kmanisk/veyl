# CoS incomplete-capability closure — 2026-11-30

Candidate branch: candidate/cos-incomplete-parity, base c1a082eeb727acf7b7bf2d2d78e3e3ea812dfdd4, working-tree candidate copied from cos-image-io. Earlier candidates and installed production remain untouched. BridgeDev-only implementation and verification, no agent delegation.

## Memory investigation

Live gateway PID 46817: RSS 9972 KiB, PSS 7799 KiB. Its dedicated managed tailscaled PID 46822: RSS 41420 KiB, PSS 26552 KiB at first sample, later 43540/28671 KiB. The host's system tailscaled PID 933 already exists. RSS is not additive private memory; system daemon PSS was not readable without privilege. The independent node is the main additional footprint, not the Rust gateway.

Four balanced disposable unauthenticated daemon pairs using Tailscale 1.104.7, state=mem:, no route publication or login: median default/tuned PSS 18697.5/16990 KiB; RSS 35890/34034 KiB; startup 50.712/50.737 ms. Tuning used GOGC=25, GOMEMLIMIT=16MiB, GOMAXPROCS=2. Only ~1.67 MiB PSS saving. Not adopted: authenticated throughput/latency unverified. Evidence ../measure_tailscaled.py, ../tailscaled-memory.jsonl, BridgeDev process mx2ke492-l65ft4 exit 0.

Existing system-node migration can remove the redundant daemon, but changes issuer/hostname and retires old OAuth tokens. System-node port 443 is occupied by BridgeDev and its legacy paths; 8443/10000 have prior external ChatGPT onboarding failures. CoS tunnel/index.ts uses separate OpenAI Secure MCP Tunnel or cloudflared transports; neither proves a zero-memory drop-in replacement. Preserve the working issuer and do not migrate or terminate either daemon without an approved ingress/reauthorization plan.

## Implemented incomplete image capability

- Reuse the existing one-shot Bubblewrap offline sandbox to decode untrusted compressed images. Mount exact executable plus read-only system binary/library trees, private namespaces, no workspace or home, no host network, no capabilities, existing seccomp filter, read-only root, die-with-parent. No extra persistent worker. The existing 4 MiB input/output, 4 megapixel, 128 MiB address-space, 2 s CPU and 4 s wall limits remain.
- Stream verified input into a memfd, avoiding the gateway's duplicate compressed-image heap buffer. Verify descriptor identity, length, timestamps and single-link condition before launching decoder.
- Explicit fresh unified Standard OAuth issuer flag `veyl up --workspace-images`. Default absent/false; issuer binding includes flag. Scope advertised only with actual authorization; audit attributed to OAuth owner. Existing issuer cannot gain scope via resume flag or raw JSON edit. Legacy OAuth and YOLO remain excluded; no automatic widening. Existing paired clients need a reviewed opt-in migration before use.
- Rust Skills pin 0e94a9e517cb2539bfd30694f5d785f610c27374, including ownership, allocation, I/O buffering and error rules. CoS pin 7b1bfad61cb6c8a7ca173fc4af1ce9be221530ec, version 2.1.57. CoS checkpoint/store.ts and checkpoints/index.ts reviewed: project tree checkpoint and restore semantics, including creation/deletion, are not equivalent to current TimeShift text-mutation rewind. Do not claim full checkpoint parity or use git reset as substitute.

## Exact local results

Optimized ELF ../preview/veyl SHA256 eba396bf12c8e9e4d6074171c6d79e4e5b4e6e691ce89eb58100b4116dc0dc64; hook ELF ../hooks-final/veyl SHA256 6d5bf90c6534e60eb7a45143f9fd522d42d0a60bbbad7ad2a7f37f95b5d942c4.
- mx2kqab2-j8lfg0: warning-denied all-target/all-feature Clippy and hook build pass.
- mx2krcv6-ygsiux and mx2kskmi-fc6kua: 2/2 OAuth hook integrations, final includes raw config widening negative control.
- mx2krtg9-vtzltr exit 0: optimized build, image 4/4, OAuth image 2/2, TimeShift 9/9, product 9/9. OAuth tests use disposable fake LocalAPI/loopback actual OAuth gateway, not a live external ChatGPT session.
- mx2kt3uu-pn83mk: git diff --check pass; production Veyl and BridgeDev active, PIDs 46817 and 1020, zero restarts, production ELF SHA256 69240a9e72071fb08cbfb70c535a724e7ac242559ded679fd07696082cd8ecdd.

## Remaining work

Priority is close incomplete capabilities before new ones: (1) project/turn checkpoint ownership, atomic guarded restore including created/deleted files, preserve index and detect conflicts; (2) supported provider/session binding and safe existing OAuth scope reauthorization; (3) full remaining tool semantics. Then original image export, bounded Code Mode, user-request/status, schedules, browser/Wayland observation and control, and provider-dependent features. No hidden provider API, auto-approval, or persistent service added. Independent dedicated ingress RAM not removed. Full locked matrix, direct sandbox attack probes, authenticated external restart/reboot, fresh performance gate and full CoS parity not certified. No install, version change, commit, push or production restart.
