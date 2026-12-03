# Phase 4 — isolated deployment acceptance

**Closure — 2026-12-03:** Owner directed Phase5 continuation after Codex final
PASS. BridgeDev mx76e6r8-a0sgyi exit0 checked existing final verifier, 50 Codex
evidence identities, three fresh-overlay disk checks and per-case receipts,
including teardown 2/2, regressions 16/16, corrected browser PASS and
no-reload RED. No fresh guest replay in this second evidence review. Historical
frozen browser RED remains; current accepted browser contract 99/93. Phase4
closed on the exact locked release, no AGY blocker; production approval separate.
See [PHASE5_OPTIMIZATION.md](PHASE5_OPTIMIZATION.md).

## Codex final acceptance — 2026-12-03

**PASS for the seven Phase 4 deployment gates under the accepted current
browser contract.** The owner assigned final acceptance to Codex. This
decision closes the Phase 4 review and supersedes the earlier corrective
verdicts and AGY handoff below. Literal frozen suite status is six PASS and
one RED. Acceptance applies to the exact locked release.

| Gate | Fresh result |
| --- | --- |
| Single-binary upgrade | Exit 0, legacy migration, reinstall, failed-start alias rollback and foreign symlink refusal |
| Schema 4 policy recovery | Exit 0, legacy rollback refusal, failed and successful forward recovery, preserved state and authenticated readiness |
| Real managed daemon | 1/1, exit 0, 1.112 s. Stale socket cleaned up, identity lease released and public URL absent |
| Real systemd preflight | 1/1, exit 0, 1.338 s. Missing/stale attestation refused and valid preflight reached unauthenticated refusal |
| Live REA and Rust Anything | 1/1, exit 0, 15.169 s. Reviewed downloads, installs, grants, real calls and REA reconfiguration |
| Live Sequential Thinking | 1/1, exit 0, 7.471 s. Real download, Standard denial before grant, successful granted call |
| Browser marketplace | 1/1 current contract, exit 0. Real sandboxed Brave in a private offline namespace |

Zero skips. The final guest run also passed both supplemental teardown tests
in 26.524 s, verifying removal of all three installed bundles, receipts,
provider registrations and client grant references, with a valid state
layout after each uninstall. The frozen provider script's uninstall comment
had no corresponding assertion. The separate teardown tests invoke the exact
live cases before adding this coverage. Fresh host-side fixture replays also
passed marketplace recovery/WAL 10/10, reviewed provider paths 2/2 and
upstream activity/allowlist 4/4, all with zero skips. Phase 3 TUI rendering
and the broad Rust/Clippy matrix retain their prior exact-artifact evidence.

The first fresh guest run was 5/6. The frozen REA wait exceeded its 90-second
operation deadline inside a 116.120-second case. The first supplemental
guest run was 0/2 after a Rust Anything wait timeout and a teardown fixture
indexed the client list as a map. Both failures remain in their serial logs.
The retry used a fresh overlay, the same restricted TLS destinations and
unchanged frozen deadlines. It corrected client lookup in the supplemental
fixture and made the guest runner's service/process absence checks explicit
failures. A fresh run of every exact guest case passed. The specific cause
of the initial install delays remains unresolved.

### Frozen browser disposition

- Supersede the historical **84**-tool cardinality with the exact **99**
  native-tool names independently asserted against HTTP and DOM inventories.
- Supersede the historical **78**-selection cardinality with the exact **93**
  eligible names in primary YOLO and secondary Standard. Preserve explicit
  opt-in for `rewind`, `rewind_restore`, `rewind_clear`, `worker_inbox`,
  `review_run` and `batch_read`.
- Accept the surviving marketplace card, Install button and upstream-control
  assertions. The final supplemental replay also checks all six exact recipe
  IDs before and after reload, an actual rejected secondary save confirmation,
  draft restoration and byte-identical policy. A fresh load must have a new
  navigation time origin and reload navigation type. The no-reload control
  reached this check and exited 1. Both normal browser launchers exited 0.
- Preserve the two prior frozen RED receipts and the fresh frozen replay.
  Its child exited 1, one failure and zero skips in 9.847 s at the JS line 49
  marketplace-card wait. The outer legacy launcher exited 0 while recording
  the child failure. A real blank page demonstrated the readiness predicate
  can return true before the dashboard exists. The historical timeout's
  precise cause was not established.

### Artifact and evidence record

- Base HEAD `d710e4e07739f1829420e1af0759c4245af293bc`; SHA-256 of the
  359-file source manifest
  `930003ec1be979a6e8a2e25d85009218d0d10c11501bff69e340ac4f2a614f58`.
- Exact release SHA-256
  `25adc38e387fff1bbd9ba9a369eccddf05212111c4174e6b7a7dbd72168c718c`;
  hooks SHA-256
  `f192b525da60bfa89f20d5d68ebb15328c012cf2052b29600b80d32d2784b52e`.
  The verifier also checked the allocator and adapter artifacts, all 19
  guest inputs before and after each boot, and all 48 historical evidence hashes.
- Final serial SHA-256
  `a6472d5acc205b3dbe2499599ff4e67a6245db171c086c3f330a85d800f09efd`.
  The receipt identifies all three fresh overlays, serial logs, seeds,
  launchers, browser logs and supplemental results. Run
  `python3 -B ../phase4-deployment/codex-final.JyNydfnr/verify_acceptance.py`
  from the candidate to validate the preserved evidence.
- Overlay backing was the verified Debian 13 recheck disk, with private
  systemd units, Node 24.22.1 and the byte-identical root-owned vendor
  `tailscaled` at the Arch-style path. Three new overlays passed
  `qemu-img check` with zero errors and powered off. Host QEMU and relay
  cleanup was verified. Stock Debian package-path compatibility, authenticated
  tailnet routing and non-x86-64 support remain outside this acceptance.

The corrections were confined to test tooling and documentation. No product
source change or rebuild was warranted. Phase 5 optimization and owner
approval for production promotion remain separate.

## Historical corrective review — 2026-12-03

**Local PASS. Independent Phase 4 acceptance remains PARTIAL pending AGY
review and historical browser disposition.** Re-ran the read-only final
verifier from the candidate. The 359-file manifest, all four artifact pins,
six retained guest passes, both guest disks, 19 payload inputs, and six
historical browser receipts verified. The first guest boot remains 0/6 and
the recheck 6/6, both with zero skips. The four unittest cases in the recheck
reported 0.162 s (real daemon), 1.370 s (real preflight), 27.980 s (live
providers), and 11.059 s (Sequential Thinking). The upgrade and recovery
scripts emitted all required completion markers. These are verified retained
guest runs. The guest used a root-owned Arch-path copy of the vendor
tailscaled, Node 24.22.1 and private unit permissions. Stock Debian package
path compatibility remains outside that evidence.

| Browser review item | Result |
| --- | --- |
| Frozen readiness and marketplace wait | Both historical runs remain exit 1. A real blank document confirms the optional-chain readiness check returns true when the dashboard is absent. The original timeout cause remains unproven. |
| Frozen marketplace cards and Install controls | All four assertions pass in the corrected replay after waiting for the dashboard to exist and be visible. |
| Frozen 84 inventory and 78 bulk counts | Current HTTP and DOM inventories match all 99 names. Primary YOLO and secondary Standard each select the exact 93 eligible names and leave all six explicit opt-ins unselected. Recommend AGY supersede the two historical counts for this release while retaining the surviving assertions and RED evidence. |
| Upstream controls and cancelled grant save | Controls present, original draft restored after switching clients, and policy bytes unchanged. |
| Reload | Earlier supplemental test could observe the outgoing document after Page.reload. Corrected test requires a changed navigation time origin, a visible dashboard, navigation type reload and six marketplace cards again. |
| Runner exit status | Earlier launcher recorded child failure in JSON but could exit zero. Corrected launcher exits with the child status and creates a fresh evidence directory. |

The corrected browser regression passed 1/1, zero skips, exit 0 on the
locked release, with no JavaScript exceptions. The no-reload control exited
1 at the new-document assertion after all pre-reload checks passed. The
launcher propagated that exit. Both used real Brave with its sandbox in a
private offline namespace. Evidence lives in
`../phase4-deployment/{corrective-browser-green,corrective-browser-no-reload}/`.
The two new scripts are `browser_corrective_contract.py` and
`run_browser_corrective_contract.py` in that directory's parent.

Reviewed retained Phase 3 integration evidence for SQLite/WAL projection,
Rust Anything path/port-map handling, sanitized TUI attribution and per-client
allowlist/revocation. The retained targeted receipt records 26/26 with zero
skips, including marketplace recovery and provider/OAuth integration.
The corrective review demonstrated test defects and required no product
source change or new build. The locked artifact identities below still apply.
No additional VM boot was needed. Phase 5 and production remain gated.

## Historical local completion and independent handoff — 2026-12-03

**Local verification complete; AGY independent acceptance pending.** All six
exact guest cases and the current browser functional contract have passed.
Four current-contract browser executions are retained; two historical frozen
browser RED runs remain unchanged. Final closure audit mx75dvd5-j5yk7g exit0:
359 locked source files, four artifacts, frozen pins/registries, 19 guest
inputs, both raw guest logs with per-case exits, both QCOW2 checks, six browser
receipts and 48 evidence-file identities verified. No new build or production
code changes. Review the read-only final verifier and receipt
`../phase4-deployment/verify_final_phase4.py` and
`../phase4-deployment/phase4-final-local-receipt.json`.
AGY review instructions: [PHASE4_AGY_HANDOFF.md](PHASE4_AGY_HANDOFF.md).
Preserve exact historical RED, no independent PASS claimed yet; formal
Phase 4 acceptance requires reviewer disposition. No production promotion
or Phase 5 optimization authorized by this checkpoint.

Started 2026-12-03 (operator's local date). **Six exact frozen deployment cases PASS in isolated guest; remaining browser functionality verified directly (three fresh current-contract passes), historical browser RED retained.** Owner directed direct BridgeDev testing rather than delegating another review. Current functional coverage 7/7; literal frozen-case success 6/7. Historical assertion disposition remains distinct from an exact frozen PASS. Phase 3 is owner closed, with independent AGY PASS and a fresh BridgeDev targeted reproduction. Phase 4 verification only; no production promotion or optimization.

## Direct browser recheck — 2026-12-03

Owner requested that ChatGPT/BridgeDev test directly. No AGY invocation, source code correction, build, or frozen-test edit. All runs used locked release 25adc38e387fff1bbd9ba9a369eccddf05212111c4174e6b7a7dbd72168c718c, exact frozen marketplace script f9e3957f51c083f5cf7cf2dda83fbc7dd6d0654d38d8b3f12e20b3af4652ff1c and helper 2ffdfece0f29f4c3f4f9c5bfe7d8305cde8c87d8ff9da8c709b7b079b179ede2, checked before and after each run. Real headless Brave, private loopback-only bubblewrap namespace, private profile/home, browser sandbox intact.

- mx74xdvp-045xwd: fresh current-contract browser PASS, six recipe IDs, exact 99 names, 93-tool eligible draft, upstream controls and actual reload; policy bytes unchanged.
- mx74xrrq-4a6rqw: unmodified historical browser 1 test failed, zero skips (wrapper exit0, exact case exit1), same JS line49 marketplace-card wait. Its visibility predicate !document.querySelector('#dashboard')?.hidden can succeed when the element is absent. This is a demonstrable predicate defect; the actual intermittent timing cause is not independently instrumented. Preserve failure.
- mx74ywdw-gyz85v: separate readiness/inventory diagnostic PASS. Waits for existing visible dashboard; all original marketplace-card/Install assertions pass; DOM and HTTP inventory exactly match the 99-name contract. Historical 84/78 expectations differ from current 99/93. Explicitly cancels grant-save confirmation, switches clients, verifies original selection restored, upstream controls and reload; config byte-identical.
- mx74zu61-noox56: separate expanded browser contract PASS; repeats all diagnostic checks with original default primary YOLO fixture as well as secondary Standard. Both bulk selections 93, exact six exclusions rewind/rewind_restore/rewind_clear/worker_inbox/review_run/batch_read remain unselected, cancellation and no policy mutation confirmed.

Evidence ../phase4-deployment/{browser-owner-recheck,frozen-browser-owner-recheck,browser-readiness-inventory,browser-primary-contract}.log and corresponding -result.json receipts. Functional browser contract PASS (three fresh successful runs, no skips), historical frozen case remains RED; no claim of literal 7/7 frozen PASS, no independent AGY verdict for this new test. Do not reduce the tool registry to satisfy stale cardinality or change frozen assertions. Direct review supports accepting the surviving browser invariants for the current contract, subject to owner disposition of the historical assertion. No additional VM boot necessary. Six guest gate receipts preserved.

## Authorized guest deployment verification — 2026-12-03

Owner authorized a fresh disposable VM, with all VM storage on /mnt/Games. Verified actual /dev/nvme0n1p5 ntfs3 mount, 357 GiB initial free, no existing QEMU worker; new directory /mnt/Games/VirtualMachines/veyl-phase4/ only. QEMU 11.1.3/KVM, 2 vCPUs, 3072 MiB, 20 GiB dynamic QCOW2. Official Debian 13 generic amd64 cloud image downloaded via HTTPS and matched published SHA512 34df5beb4e112480ee30c205083cc0890ca2b9f27471b15dcf183799c3c5a547ce0b5fa75fcf1447a353ba077a9da1fee2820ef147027a977c57ffc3f8fe7af0; vendor SHA512SUMS.sign URL returned 404, no independent image-signature claim. Actual guest glibc 2.41, systemd 257, root-owned bubblewrap, UID1000. Read-only seed and explicit test payload; no shared host mounts, passthrough, host-port forwards, host bus, production state or credentials. QEMU restrict=on, IPv6 disabled, only five fixed public-IP TCP/443 relays for Debian archives, vendor Tailscale packages, npm, GitHub and GitHub release assets. TLS certificate and apt signature checks retained. No tailnet login or public route.

Exact Phase 3 release 25adc38e387fff1bbd9ba9a369eccddf05212111c4174e6b7a7dbd72168c718c, hooks, original v0.6.0-beta multi-ELF and v0.6.1-beta single ELF, four frozen deployment scripts, frozen product_features/shared_oauth helpers and seven accepted-source helper files; all 19 staged file hashes checked before and after each guest run. Original test scripts/pins unmodified. Host payload manifest and guest logs retained.

First boot mx74jgbc-1p0wla exit0 (guest shutdown only; six actual frozen case exit1, no skips, serial.log preserved). Single-binary legacy migration/reinstall reached PASS but broken-ELF fixture rejected as unsafe/non-owned; forward-recovery fixture rejected similarly. Debian package installs genuine tailscaled under /usr/sbin rather than /usr/bin; both exact daemon cases failed at path checks. Real Rust Anything install reached ready, REA and Sequential Thinking downloaded actual reviewed artifacts then failed provider health and rolled back on Debian Node20. Registry metadata confirmed REA engines ^22.23.4 || ^24.22.1 || >=26.12.1, Sequential Thinking >=24. Do not erase first RED.

Second boot mx74qfi0-1fjt53 exit0, separate disk-recheck.qcow2 backing original disk.qcow2 (first-run data preserved). Guest-only fixture corrections: nested transient user-manager unit UMask=0077 and test shell umask077; official Node24.22.1 archive HTTPS + SHA256 6c172a9ab6718f7b801fb5a7bd486af2ee5e32758086a04b84fcce2aa77095e6 checked host/guest; guest dpkg-divert preserves packaged Node20, installs exact Node24 binary at /usr/bin/node. Genuine vendor Tailscale 1.106.3 root-owned bytes copied from /usr/sbin/tailscaled to Arch-style /usr/bin/tailscaled (identical SHA256 17d299d0d7a9e188516729bc56fb1d95378b90bb0c8798e77fce41685864ab37, 0755 UID0), global guest tailscaled stopped/disabled; no changed ownership guard or frozen assertion. This is a compatibility fixture for the Arch-style deployment contract, not proof that stock Debian's native package path is supported. Initial fixture file metadata not recovered after reboot; permission-mode cause inferred from unchanged-ELF success with stricter umask, not directly proven.

| Exact deployment gate | Recheck result |
| --- | --- |
| managed_tailnet real daemon startup/stale socket/lease/unauthenticated cleanup | PASS, actual vendor binary, Arch-path fixture; 0.157s |
| managed_tailnet real systemd preflight namespace | PASS, actual systemd transient units, no skip |
| single_binary_upgrade.py | PASS all four markers: migration, reinstall, failed-start alias rollback, foreign symlink refusal |
| policy_recovery_service.py | PASS schema4 rollback refusal, failed/successful forward recovery, preserved policy/jobs/goals/audit/authenticated readiness |
| marketplace_install real REA and Rust Anything | PASS real downloads, provider probes and calls/configuration, 27.980s |
| marketplace_install real Sequential Thinking | PASS real downloaded provider, grant/call/Standard denial |
| marketplace_install frozen browser | RED retained; current 99-tool real-browser supplemental PASS from prior checkpoint; independent historical contract disposition remains |

Receipt mx74t49d-b4lxed exit0: 6/6 second-run exact cases PASS, zero skips, original 6 failures retained. 19 payload pins and original image SHA512 reverified; qemu-img check both disks exit0, zero check errors; both guests powered off, no QEMU process. First serial SHA256 5526535b99ce1e51659871ea2a251e0734d6003c9a159004069ffd03d71ce6c2; recheck serial SHA256 8157474506da8ae7dc1f17c8fafdc696f369e513de5b0fe8ba56ed2b35bba574. Raw evidence /mnt/Games/VirtualMachines/veyl-phase4/{serial.log,serial-recheck.log,phase4-vm-results.json,payload/INPUT-SHA256SUMS,prepare_payload.py,guest-bootstrap.sh,guest-recheck.sh,nested-run.sh,tls_relay.py,verify_vm_results.py}; copied receipt ../phase4-deployment/guest-results.json. Disk chain retained; do not delete/rebase first disk while recheck disk depends on it. No source code changes, dependency changes to Veyl, host installs, service restart, promotion, commit or version bump.

Next: independent disposition of historical frozen browser RED vs exact current 99-tool browser PASS, review guest fixture adjustments and receipts. Phase 4 remains partial until that gate is accepted; alternate architecture and unapproved live desktop expansion remain separately scoped. RSS optimization stays Phase 5 only.

## Frozen Phase 3 entry

Base HEAD d710e4e07739f1829420e1af0759c4245af293bc; uncommitted source state preserved. Release SHA256 25adc38e387fff1bbd9ba9a369eccddf05212111c4174e6b7a7dbd72168c718c; hooks f192b525da60bfa89f20d5d68ebb15328c012cf2052b29600b80d32d2784b52e. Exact 359 files, 56 frozen pins, 3 registries, allocator and adapter identities verified mx6hgob5-z4pnqb exit0. Pre/post AGY manifests differ only HANDOFF, STATUS and PHASE3_MILESTONES. Guarded fingerprint 56d64eb18700a63d8dd24086b84bca0026743f371d659d02a8dca63fd75cb89b; exact manifest SHA256 930003ec1be979a6e8a2e25d85009218d0d10c11501bff69e340ac4f2a614f58. Retained separately in ../phase3-accepted-lock/ (mx6hkoxw-xe99ow exit0), full file copy and four binary artifacts verified; no Git commit/tag, no production deployment. This is a content-addressed checkpoint copy, not an OS-immutable filesystem. Preserve original Phase 3 raw evidence ../phase3h-final/.

AGY matrix receipts read: 35/35 release suites, 195 passes and 1 intended skip; 29/29 hooks suites, 273 passes zero skips; supplemental 6/6 suites, 33 passes and 4 intended release-only skips. AGY reports 200 Rust passes, V7 8/8 and M8 29/29, Clippy, allocation ceilings and read TOST PASS. BridgeDev mx6hiqu2-z61i4c exit0 independently reproduced 26/26 targeted (extra recovery/WAL 10, real-provider paths 2, activity/allowlist 4, provider turns 8, outbound OAuth 1, scope reauthorization 1). No skips, unchanged ELF. This is a targeted double verification, not a second full allocator/performance/matrix rerun. Phase 5 RSS disposition preserved.

## Historical pre-guest seven exact deployment gates

Controlling list: COS_PHASE2_FINAL_DISPOSITION.md lines 120–134. Do not confuse the supplementary evidence with execution of the seven exact cases.

| Gate | Current status | Evidence and exit requirement |
| --- | --- | --- |
| Real managed tailscaled unauthenticated lifecycle | BLOCKED (not executed) | Offline private namespace verified, UID map 1000->1000 only; distribution tailscaled owner becomes 65534; no manager/cgroup. Need trusted root-owned distro executable in isolated guest, empty state, exact frozen case, no login/public route. |
| Real systemd preflight namespace | BLOCKED (not executed) | Same missing real guest user manager/cgroups; cannot use live host manager. Preserve exact stale/missing attestation controls and skip rule. |
| Single-binary upgrade | BLOCKED (not executed) | Frozen script stops mcp-gateway.service and uses 7331; must isolate real manager and network before running exact old/new artifacts. |
| Policy-recovery service | BLOCKED (not executed) | Same service-stop hazard; genuine nested guest manager, exact old/new artifacts and authenticated readiness needed. |
| Browser marketplace | RED frozen / supplemental current-contract PASS | mx6hmakf-s5p0x5 wrapper exit0, frozen case exit1, 1 actual test, no skip. New failure at JS line49 waiting for cards (prior line47); mx6holso-256kqi diagnostic exit0 confirms HTTP 200, six recipes, 116 metadata entries, 99 native tools; mx6hqmut-v2xnom current-contract exit0, real Brave 158.1.100.59, sandbox retained. Frozen test expects 84 tools/78 selected; current source Tool::ALL 99. Readiness timing difference observed, exact cause of intermittent line49 not established. New separate test waits for real visible dashboard, verifies all 99 names, six recipe IDs, install buttons, Standard bulk draft excludes six historical opt-ins, server controls and actual reload; policy bytes unchanged. Needs independent review/disposition of historical frozen failure before gate closure. No frozen assertion modified. |
| Real REA and Rust Anything download/install E2E | BLOCKED (not executed) | Real installed provider copies and read-only calls PASS in Phase 3, not proof of download/install. No isolated guest with outbound access, no installed slirp4netns/pasta/passt. Exact reviewed download recipes must execute in authorized guest without ambient credentials. |
| Real sequential-thinking download/install E2E | BLOCKED (not executed) | Same guest and external provider download requirement. No substitution with fake registry or copied existing bundle. |

Thus 0/7 exact deferred gates currently certified; one frozen RED with supplemental positive browser evidence and six infrastructure-blocked. Not a new verified gateway correctness defect; investigate exact frozen case in compatible guest and seek review of inventory contract. Browser and provider proofs are not permission to promote. Optional desktop expansion and non-x86-64 remain outside these seven; no compositor operations or cross-platform support asserted.

## Historical pre-guest next safe execution

Obtain explicit authorization for a new disposable Linux guest, isolated from host disks, sessions, systemd bus, credentials and network routes; no modification of existing VMs. KVM device exists, QEMU x86-64 available, but no approved guest image or manager provisioned by this checkpoint. Need private guest systemd user manager/cgroups and distro tailscaled, Node, Python, browser with sandbox intact, and reviewed guest-only egress for pinned provider download cases. Do not run frozen manager tests on host or relax executable owner checks. No root/package installs, new host services, credentials, mounts or networking changes authorized here. If guest prerequisites cannot be fulfilled, keep gates blocked. Do not advance Phase 5 or promotion without required disposition. Retain exact artifact and lock pins across guest transfer.

Evidence root ../phase4-deployment/: phase3-locked-provenance.json, phase3-recheck-results.json and raw logs, frozen-browser.log/result.json, browser-diagnostic.log/result.json, current-browser-contract.log/result.json; accompanying runners preserve original frozen script/helper hashes. No production code changes, builds, commits, tags, pushes, or deployment in this checkpoint. Before any later promotion revalidate installed identities and exact candidate, preserve rollback and operator inspection.
