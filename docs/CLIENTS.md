# Connect MCP clients

## Direct OAuth MCP and unified gateway

Use the public MCP URL printed by `veyl up`. Veyl's unified gateway serves
local static bearer clients and remote OAuth connections. For shared
HTTPS :443, the URL is `https://<host>/veyl-oauth/mcp`.

Start the connection from your client, then paste the code from Veyl's
authorization page into `veyl connect`. Remote clients use Streamable HTTP,
OAuth discovery, dynamic client registration and PKCE S256. Veyl binds the
one-time code to the registration, redirect URI, requested resource and
PKCE challenge. The browser continuation alone cannot authorize a client.

New connections inherit `default_mode`. A YOLO default requires local
native-access confirmation for each new connection. `veyl clients list`
shows registrations, and `veyl clients revoke ID` revokes their access and
refresh credentials. Use `veyl disconnect ID` to revoke a single client after local confirmation. A disabled static registration can be permanently removed with `veyl clients remove ID`; this retains audit history and refuses removal while referenced or while any job is active or uncertain. Use `veyl standard ID` to downgrade a specific
client. Explicit local elevation of an already redeemed persistent connection
keeps it paired; old expiring grants still require reauthorization.

A new unified connection has a rotating refresh credential that remains
valid across restarts until revocation. Access tokens expire after 15
minutes. Replaying a recently replaced refresh token revokes its family.
Veyl keeps the latest 256 replaced refresh-token verifiers and rejects
older tokens. Earlier expiring grants retain their configured lifetime.
If your client loses its refresh credential, reconnect with a fresh code.
Older executables cannot read OAuth snapshots that contain these new
persistent connections. Use a compatible recovery bundle and retain the
current OAuth registry, audit and client state during recovery.

The local dashboard can still inspect and approve grants. Existing low-level
`veyl login`, `veyl oauth setup/run` and explicit `veyl connect --config PATH`
remain available for established workflows.

## Exact text reads on Linux HTTP

The default `read_file` response is plain UTF-8 text. Some client
adapters trim surrounding whitespace after receiving the MCP response.
For whitespace-sensitive edits, opt in to the JSON representation:

```json
{"path":"relative/file.txt","format":"json"}
```

Decode the returned JSON object's `text` field and check `size_bytes`
against its UTF-8 byte length. This preserves tabs, CRLF, trailing spaces
and final newlines without requiring command execution. The default text
format, read limits, scope and grants are unchanged. The optional format
is advertised by the Linux HTTP gateway; it is not part of the legacy
stdio contract.

## Existing bearer-authenticated connections

Give each client an independent bearer and explicit tool grants. Connect
to the local MCP URL `http://127.0.0.1:7331/mcp`, or the dedicated HTTPS
MCP URL printed by `mcp-gateway serve plan` after private activation. The
dashboard address is separate.

## Shared mode selection

For policy version 4, a local operator can explicitly set the same mode for every enabled client:

```sh
veyl yolo
veyl standard
```

These commands set the global mode and apply it to all enabled static and OAuth clients; the local dashboard's global selector has the same semantics. Explicit single-client overrides (`veyl yolo CLIENT` or `veyl standard CLIENT`) remain available and are replaced by the next global selection. Disabled clients remain disabled. New OAuth pairings inherit the global mode and require local consent for native access. Static policy and OAuth grant changes are separately durable and audited; if one fails, the CLI reports partial failure rather than success. Retry the global command after resolving the reported error. Legacy schemas require explicit migration. `veyl mode` prints only `Yolo` or `Standard` (the global default); `veyl mode list` and `veyl clients` retain detailed inspection; `veyl help advanced` lists compatibility commands.

## Codex

Supply `VEYL_MCP_BEARER` from your local secret manager to the Codex process.
Register a Streamable HTTP server for the same account/profile that launches
Codex:

```sh
codex mcp add veyl --url http://127.0.0.1:7331/mcp \
  --bearer-token-env-var VEYL_MCP_BEARER
codex mcp get veyl
```

An actual disposable Codex app-server session completed authenticated tool
discovery and forwarded a custom upstream call through Veyl.

## Gemini CLI and Antigravity

For standalone Gemini CLI, add Veyl to the user-private `mcpServers` object
in `~/.gemini/settings.json` using Streamable HTTP. Keep the bearer in the
environment of that client process.

```json
{
  "mcpServers": {
    "veyl": {
      "httpUrl": "http://127.0.0.1:7331/mcp",
      "headers": { "Authorization": "Bearer ${VEYL_MCP_BEARER}" },
      "trust": false
    }
  }
}
```

For Antigravity, use the installed client's MCP settings to register the
same HTTP URL and Authorization header in its private profile. Keep
credentials out of command arguments, logs, and shared project settings.
The disposable Antigravity CLI verified gateway authentication and
upstream discovery. A Gemini model-driven call needs a separately
authenticated Google session. The standalone Gemini CLI configuration
follows the [Gemini CLI MCP documentation](https://geminicli.com/docs/tools/mcp-server/).
