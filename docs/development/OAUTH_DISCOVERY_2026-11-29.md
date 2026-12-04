# Automatic OAuth discovery checkpoint

**ROOT CAUSE ISOLATED (IPv4-PROVED); CANDIDATE READY FOR OPERATOR CUTOVER.** Follow-on candidate `../release-chatgpt-443/veyl` (SHA-256 `bf71791abefdf8e0ce53522723db4391c5045eb402a3960ef7a7996941c55a1a`) supersedes `../release-oauth-discovery/veyl` (`0dbc3b3f...`). Live wire verification proves Veyl + Funnel `:10000` serves TLS 1.3, HTTP/1.0..HTTP/2, `HEAD`/`GET`/`OPTIONS`/`POST`, and `Expect: 100-continue` cleanly across all three public IPv4 relays; ChatGPT's cloud `oauth_config` times out on non-standard ports (`:8443` and `:10000`) while accepting `:443` on the same hostname. See `../ROOT_CAUSE_REPORT_2026-11-29.md` for transport diagnostics, `:443` tombstone cleanup, and independent port-443 cutover options.

Original `release-oauth-discovery` checkpoint notes follow:

# Automatic OAuth discovery checkpoint (prior revision)

**PARTIAL.** Two reproducible HTTP compatibility defects are fixed in the
candidate. The cause of the reported ChatGPT cloud timeout remains
unconfirmed. The real onboarding gate is open.

## Production observations

Veyl 0.9.1-beta is active on public port 10000, PID 179846, with zero
restarts. Its exact installed SHA-256 is
`c14f6275694eeb410e2dd3d3bdf6c25af77f33d004d8b2bf345744f8bfb91867`.
BridgeDev is active on port 443, PID 974. Its public root proxies to
loopback port 3000. Veyl owns a distinct foreground port 10000 lease
proxying to loopback port 7331. No production routes or state were changed.

The operator reported an HTTP 500 after 30.29 seconds from ChatGPT's
`/backend-api/aip/connectors/mcp/oauth_config` with `Request timeout`.
That URL belongs to ChatGPT. It is not a Veyl response. The active issuer
registry had zero registrations, zero families and no OAuth transaction
history. This establishes that registration did not commit. The prior
build emits no per-request trace for this unified OAuth entry point.

## Source and wire comparison

| Area | BridgeDev on 443 | Veyl on 10000 |
| --- | --- | --- |
| Public ingress | Persistent Tailscale Funnel root. The installed bridge verifies its existing route and supports an explicit provisioning path. | Independent foreground Funnel root. The gateway holds the lease socket. An isolated daemon fixture verifies owned-route removal on crash and recovery. |
| Authentication | Secret-path or bearer gate in Express. The public compatibility path has no OAuth discovery metadata. | HTTP 401 with a resource metadata challenge, OAuth public-client DCR, PKCE S256, exact redirect and resource binding, local one-time code, durable refresh rotation. |
| HTTP and session | Express JSON parser and MCP SDK Streamable HTTP with JSON responses, persistent transport sessions and optional stale-session recovery. | Hyper HTTP/1 behind Tailscale, bounded headers/body, JSON-RPC responses, 202 for initialization notifications, and a separate OAuth family check for each request. Authenticated GET has no SSE stream and returns 405. |
| Host and forwarding | Express routes after Tailscale termination and applies the token boundary. | Exact Host and proxy envelope checks require the pinned authority and HTTPS forwarding. Origin-bearing OAuth requests are rejected. The anonymous challenge carries the exact issuer port. |
| Discovery | 404 for protected-resource and OAuth server metadata. Browser MCP CORS preflight returns 204. | GET on the protected-resource and server metadata returns 200. The issuer, resource and endpoint ports match. Invalid proxy and browser Origin envelopes retain their existing 403. No redirect is needed before DCR. |
| Connection closure | Node/SDK manages keep-alive and per-session transport. | HTTP/1 OAuth listener disables backend keep-alive. Both public HTTP/1.1 and HTTP/2 probes completed with a valid TLS chain and a finite response. |

Direct public IPv4 relay probes returned 401 from both services on all
three addresses. The matched HTTP/1.1 and HTTP/2 checks returned Veyl's
challenge and both GET metadata documents. Public DNS also advertises
IPv6. This workstation has no default IPv6 route. The immediate IPv6
connect failures on both ports provide no evidence about OpenAI's IPv6
egress. Neither the live HTTP sample nor BridgeDev's secret-path success
proves that ChatGPT's OAuth service can reach this endpoint.

## Reproduced defects and changes

- The installed binary returned 405 for HEAD against all three metadata
  paths. The candidate returns 200 with the same metadata headers as GET
  and an empty response body. The authorization page remains GET-only.
- The installed binary returned 415 for DCR using
  `application/json; charset="utf-8"`. Its exact comparison also
  rejected Fetch's default form encoding,
  `application/x-www-form-urlencoded;charset=UTF-8`. The candidate
  accepts one explicit UTF-8 parameter on OAuth registration and token
  requests. Duplicate headers, unsupported charsets and extra media
  parameters remain rejected. The operator endpoint's media-type check
  remains exact.
- Optional `VEYL_OAUTH_HTTP_TRACE=1` records up to 128 handled public
  OAuth HTTP requests per runtime. It writes fixed route/method/ingress
  labels, a local ordinal, the processing stage, status and elapsed
  time. The event distinguishes a prepared HTTP response from an
  interrupted handler. The diagnostics omit raw URLs, query strings,
  host and forwarding values, user agent, request and response bodies,
  client or session identifiers, tokens and codes. The disabled default
  adds no watcher or logging.

OpenAI supports dynamic registration when Veyl advertises a DCR
endpoint. ChatGPT's published flow uses protected-resource metadata
and S256. The guide describes callback-specific redirect URIs for
providers that do not advertise RFC 9207 issuer identification.
Veyl continues to pin the exact registered redirect and resource.
See [OpenAI's authentication guide](https://developers.openai.com/plugins/build/auth).

## Mandatory live gate

Keep the issuer at `https://example-tailnet.ts.net:10000`. After the
operator approves the exact bundle, enable the temporary diagnostic for
one service start. Validate the trace with an anonymous public 401 and
both public metadata requests. Retry the ChatGPT OAuth setup using
only the MCP URL and OAuth selection.

A trace with no matching request narrows the failure to before parsed
OAuth HTTP reaches Veyl, assuming the trace was validated and still has
capacity. A trace with a matching request gives its route, response or
last handler stage. Preserve the UTC time and ChatGPT request ID if
available. Verify the actual code flow, an authenticated tool call,
refresh following an approved service restart and physical cold-boot
behavior before claiming release acceptance.

## Artifact and evidence

The exact optimized candidate is `../release-oauth-discovery/veyl`
relative to the source root. The sibling `SHA256SUMS`,
`SOURCE_SHA256SUMS` and `RECEIPT.json` record its identity and checks.
See `../oauth-discovery-evidence/` for baseline-negative tests, live
wire evidence, guarded test logs and the matched loopback measurements.
