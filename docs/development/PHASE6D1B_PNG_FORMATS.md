# Phase 6D.1b — expanded strict PNG export

Targeted PASS. Based on integrated source snapshot 394 entries
67c47d7a925fb20ceca02ccdd769882b68fdec676d2dc4040ae5df33c69e183b;
the base's later documentation-only seal is
04350ecf7a3382efe011e9f564af2fdfa563faf85f3865789e85cfc7fbcabe77.
No original candidate edits beyond its separate qualification documentation.

Signed save_image supports static non-interlaced grayscale (1/2/4/8/16),
indexed (1/2/4/8), RGB/grayscale-alpha/RGBA (8/16) PNG. Retain strict
chunk allowlist; optional palette permitted only for indexed PNG, tRNS
validated against sample or palette bounds, no APNG or arbitrary metadata.
Calculate packed row length, require complete zlib stream and checksums,
and unfilter indexed rows in place to reject out-of-range indices even
if a decoder would substitute a color. Retain 512 KiB encoded, 4 MP,
4096 dimension, 32 MiB decoded caps and child resource limits. Exact
publication bytes and checksum guard, signed grants and checkpoint
mutation boundary unchanged. No dependency change. Interlaced PNG,
JPEG, GIF, WebP export and authenticated provider asset retrieval remain
outside this implemented subset.

RED mx7xicxt-mpd757: two expected positive failures, negative test
already passed by format rejection. Clippy first run mx7xk6ls-ihpw08
flagged fixed chunk parsing; corrected mx7xlm4l-zuryuq exit 0.
Release mx7xmgfp-2lcfty exit 0, ELF
9873cac69749117b41d074a8669b78ecc3ffe507eda75ac5ffd4797cf2aeef28;
fingerprint 09c62fdbf8c50cc8a10d6a507f00339ba5408b94e60e7e6a2ea7b931b48fa9ad.
New PNG 4, exact digest 3, signed export 6, view 4, OAuth 2, provider 8:
27/27, zero skips. 38 pins verified. Fixture includes every filter,
packed partial palettes, alpha, 16-bit, invalid index and stream.
No final full qualification or production promotion.
