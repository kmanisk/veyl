# Phase 6D.3b — native windows and local output capture

Targeted PASS, 2026-12-04. Integrated successor to 6E.2a, without new
dependencies, installation, policy changes, or live-desktop interaction.

- `veyl platform --desktop-windows`: bounded native Sway GET_TREE over
  authenticated IPC; only Wayland application ID, window ID, workspace,
  focus, floating and geometry. No window titles, PID or filesystem paths.
- `veyl platform --desktop-screenshot --output NAME --confirm-capture`:
  explicit local operator capture using trusted installed grim and the
  authenticated Wayland connection inherited via WAYLAND_SOCKET. Unique
  active output, bounded geometry, 4s wall deadline, 16MiB output ceiling,
  PNG structure/CRC and dimension validation; output geometry rechecked.
  Raw PNG on stdout, no implicit write. No pathname reconnection.
- This is the local operator path, not a portal authorization implementation,
  remote MCP capture/control grant, or input-injection capability. Capture
  requires grim and Sway. Geometry checks are not an atomic compositor snapshot.

Guarded release ELF
`a33a63e22f51b17ba0dc64eb65793a74231b436328b0a93fdd5138d061a11e58`.
Build-time fingerprint
`2a2ee55f2d354496ca310dfabd4af4189db78a5eabd716b342d12b5c95b4f9ee`.
First Clippy rejected fcntl_dupfd availability on Linux; corrected with
fcntl_dupfd_cloexec plus fcntl_setfd in the one-shot process. Warning-denied
Clippy then passed (mx7y133w-8s4xgr). Release build succeeded
(mx7y1wuy-udm6aj); prior candidate RED for missing command retained.

Window/capture 4, desktop observation 4, Wayland operator 5, browser
discovery 3, PNG formats 4, image view 4 = 24 targeted passes, zero skips
after correction. Real private Sway/foot and Brave used. Initial browser
suite failed in TemporaryDirectory teardown after browser assertions:
Chromium descendants raced directory deletion. Corrected test-only fixture
leaves its profile to private bwrap PID namespace/tmpfs teardown, checking
isolated fixture flag and tmpfs mount; same exact release replay 3/3
(mx7y9znm-47blz3), extra real-browser replay 1/1 (mx7yae1a-0xbsk5).
Original targeted-results.json and failing log preserved. Build fingerprint
predates this test-only correction and later documentation; do not equate
the final source seal with that original build fingerprint.

Full combined release/hooks, allocator/read equivalence, independent
security acceptance and real-provider verification remain outstanding.
Browser document snapshots/actions, scoped remote desktop grants and
portal consent, recurring schedules, remote backend and provider-bound
image delivery remain incomplete. No production promotion.
