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

## Local provider-session revocation (isolated candidate)

Inspect the private session registry using the candidate executable and
an explicit absolute configuration path:

```sh
veyl provider-sessions list --config "$HOME/.local/state/veyl/clients.json"
veyl provider-sessions revoke --client CLIENT_SHA256 --session SESSION_ID \
  --generation N --confirm --config "$HOME/.local/state/veyl/clients.json"
```

Use the client digest, session ID and generation returned by the list
operation. The second command is an explicit mutation. A stale generation,
wrong owner, unavailable audit or busy registry refuses the operation.
Revocation is serialized with signed admission and persisted in the
authenticated registry. Its audit intent precedes durable publication;
an uncertain publication/outcome requires inspection, not blind retry.
Revoked sessions retain their conversation and transport tombstones, and
their old signed calls and resume/recovery cursors are denied. Existing
inert human requests cannot be resolved on a revoked record. This does
not revoke bearer credentials or ordinary unsigned tools, revoke the
provider key, cancel already-admitted execution, or prevent a genuinely
new authorized conversation. Use the established client/job controls
for those broader actions.

The additive `revoked_at` field is absent on legacy records. Publishing
the first tombstone requires a durable reader-compatibility marker in
`~/.veyl-update-backups/persistent-format`. Use the same per-user `HOME`
for the installed gateway and updater. The operator command acquires
the updater lock before the policy and registry locks, and refuses a
pending update journal. Updaters and backups without revocation reader
support cannot replace the managed executable after the marker exists.
Before revocation, the managed installation can still use compatible
state-5 readers under the ordinary update rules.

If a crash occurs before registry publication, the earlier session is
still valid and the compatibility marker may already be present. Inspect
the exact session and generation before retrying. After publication, the
tombstone survives a lost response, and repeating the same command
returns its status without a second revocation event. An intent with no
outcome may remain in the audit ledger. Keep the marker and tombstone.
Recover an interrupted update with a verified compatible bundle using
`veyl update --recover-forward BUNDLE` when rollback is refused. This
fence governs the native updater in its managed home. It cannot prevent
an operator from manually replacing executable or state files.


## Reference scope

`examples/provider_adapter_fixture.rs` is a test-only Rust executable,
not a shipped adapter or a real browser observer. `tests/provider_adapter.py`
drives it through an isolated process and sends successful proofs to the
retained candidate gateway. Negative inputs are synthetic; a malicious
signer may still emit invalid proofs, which the gateway must independently
reject. Same-UID external compromise and key theft are outside this contract;
revoke/replace a compromised enrollment. Real provider integration requires
separate authorization and security review.