# Optional provider adapter contract — V1

Phase 3C reference fixture, not a browser integration. The operator requested
3C before 3B; the Linux boundary remains pending. No gateway tool, listener,
signing key, browser launch, service, permission or runtime dependency is added.

## Transport and trust

An explicitly enrolled local provider observes a real authenticated MCP
initialization and the exact request bytes. The existing
`Veyl-Provider-Binding` challenge is 88 bytes (client digest, 24-byte
session, authorization digest), base64url without padding. The operator pins
the provider ID and Ed25519 public key in that client's existing
`provider_turn_keys` policy. A trusted controller pins the adapter executable
digest, launches it on demand with private anonymous pipes, supplies only the
observed binding and request evidence, and enforces a deadline. There is no
listening adapter endpoint or unauthenticated loopback control service.
The reference fixture uses disposable freshly generated test keys and a
read-only executable/key mount in an offline Bubblewrap namespace; it sees
neither gateway configuration nor the workspace. The gateway never signs.

## One-shot wire format

All lengths are byte lengths; integers are big endian. One input frame,
then EOF; one output frame, then exit. Maximum exact MCP body: 1,048,576 bytes
(existing HTTP cap), minimum 1. No compression or extension fields.

| Request field | Bytes | Rule |
| --- | ---: | --- |
| Magic/version | 8 | ASCII VYADPT01 |
| Requested capability mask | 1 | Exactly 0x01: sign observed MCP evidence |
| Claims | 272 | Existing VEYL-PROVIDER-TURN-V1 fixed-width encoding |
| Body length | 4 | Unsigned, 1..1,048,576 |
| Exact observed MCP body | length | SHA-256 must equal claims.request_sha256 |

The only negotiated capability is 0x01; no implicit downgrade, unknown
bits or additional fields. This capability is **not a tool grant**. The
adapter treats the body as opaque bytes, never executes or modifies it.
No approval, browser control, script execution, cookie, clipboard or
screen capability. The fixture checks provider ID, structural claim IDs,
body hash and time window; the gateway independently verifies trust,
session/authorization binding, replay and turn progression at admission.

| Response | Encoding |
| --- | --- |
| Success | VYADPT01 + status 0 + selected mask 0x01 + 272-byte claims + 64-byte signature |
| Refusal | VYADPT01 + nonzero status + mask 0; no proof or diagnostic payload |

Refusal codes: 1 version, 2 capability, 3 malformed/truncated/trailing frame,
4 size, 5 invalid claims/hash/time/provider, 6 signing failure. A controller
must reject incorrect response size/version/mask/status and never forward
a refused or incomplete proof. Convert the successful 336 evidence bytes
to unpadded base64url for the existing `Veyl-Provider-Evidence` header, and
send the exact original body over the authenticated MCP transport.
No request-ID fallback, no signing endpoint on the gateway.

## Lifetime and effects

The reference controller uses a 3-second per-invocation deadline, kills/reaps
its owned fixture on timeout, and never sends an MCP request when the adapter
refuses, disconnects or fails. It never retries or replays automatically.
After gateway admission, existing MCP cancellation and durable receipt
semantics apply; a lost reply does not prove that no effect occurred.
Only the existing gateway permission checks authorize direct or nested
tool calls. Revocation is checked at admission; an old proof is not a grant.
Local human-request approval remains operator-only. No new persistent state
or change to checkpoint publication/recovery.

## Reference scope

`examples/provider_adapter_fixture.rs` is a test-only Rust executable,
not a shipped adapter or a real browser observer. `tests/provider_adapter.py`
drives it through an isolated process and sends successful proofs to the
retained candidate gateway. Negative inputs are synthetic; a malicious
signer may still emit invalid proofs, which the gateway must independently
reject. Same-UID external compromise and key theft are outside this contract;
revoke/replace a compromised enrollment. Real provider integration requires
separate authorization and security review.