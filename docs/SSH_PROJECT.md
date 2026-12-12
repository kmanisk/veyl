# External SSH project preview

Install or copy the exact candidate binary to a deliberately chosen
remote Linux host using your existing approved deployment procedure.
Do not replace a running gateway. The remote helper must be available
at the explicit configured path and run as an ordinary user.

Create an operator-owned private JSON file (mode 0600), e.g.
`/home/user/ssh-project.json`. Use actual operator-selected key and
known-hosts files. Verify host fingerprints independently before
adding them to the known-hosts file; Veyl never accepts unknown keys.

```json
{
  "host": "server.example.org",
  "user": "developer",
  "port": 22,
  "identity_file": "/home/user/.ssh/project_ed25519",
  "known_hosts_file": "/home/user/.ssh/project_known_hosts",
  "remote_veyl": "/home/developer/bin/veyl",
  "workspace": "/home/developer/project"
}
```

Paths must be absolute and contain no spaces or shell metacharacters;
host names and IPv4 are currently supported. Identity key must work
noninteractively; agent and password authentication are disabled.
Do not remove the private-key passphrase for this preview: use an
appropriately provisioned dedicated key if approved by your security
policy. The known-hosts file must already contain the verified host key
(in [host]:port notation for nondefault ports). The workspace must be
owned by the remote user and not group/world writable.

```sh
veyl ssh-project read --project /home/user/ssh-project.json --path README.md
veyl ssh-project mcp --project /home/user/ssh-project.json
```

The latter is a standalone stdio MCP server exposing only read_file,
with exact relative path. The caller starts it explicitly with the
trusted config path. No auto-registration or live gateway grants.
Stop/restart the adapter to change its configuration. Every read
opens a separate bounded SSH connection. Errors do not retry or
fall back to another identity or remote route. No read outside
the explicit remote workspace, symlink, hardlink or nonregular file
is admitted. File limit 65536 bytes, UTF-8 only. The operator must
choose a workspace that does not include confidential files.

For an isolated real OpenSSH exercise with temporary keys and no
production credentials:

```sh
MCP_GATEWAY_BIN=/absolute/path/to/candidate/veyl python3 -B tests/external_ssh_project.py
```

Requires the existing OpenSSH client/server and ssh-keygen on Linux,
without installing a service or sudo. See EXTERNAL_SSH_REPORT.md for
exact test scope and limitations. This is read-only, not remote command
execution or full CoS parity.

## Standalone directory inspection

Add `"inspect": true` to the operator's project JSON to enable `list`
and `stat` on the CLI and `list_directory` and `get_file_info` on the
standalone MCP server. Use path `.` for the workspace directory itself.
Run both ends with a binary that supports inspection. Legacy read requests
retain their original wire shape.

Listing returns up to 128 approved entries in name order and signals
truncation. The scan examines up to 4,096 entries. Each entry reports a
file or directory type and, for a regular file, its byte size. Metadata
and listing reject or omit symlinks, mounted children, multiply linked
files, special files and entries with unsafe ownership or permissions.
The read content limit remains 65,536 bytes.

## Gateway project catalog

In a managed v4 policy, add a project under `ssh_projects` with the
fields `connection` (the standalone connection JSON) and `clients`
(an array of explicitly approved static client IDs). Use a lowercase
project ID of at most 32 alphanumeric, hyphen or underscore characters.
Put the project's identity and known-hosts file directly in the
policy's sibling `ssh-project-credentials` directory. That directory
requires mode 0700. Keep both files privately owned with mode 0600.

A static Standard client also needs `ssh_project` in its tool grants.
Open the paired local dashboard's Clients page to inspect the project
IDs and grants. Call `ssh_project` with `{"operation":"discover"}`,
then use the returned `project_id` in a read, list or stat request.
Remove the project or client grant to revoke access. Existing MCP
sessions evaluate the current grant on each call. Pairing, OAuth,
local filesystem access and YOLO do not confer SSH access.

## Operator text mutations

Add a private, separate remote audit file as `write_audit` in the
standalone JSON. The audit file must be outside the workspace, in an
operator-owned directory with mode 0700. Use a dedicated remote account
and key scoped with OpenSSH `restrict,command="..."`. The forced
command must pin the remote Veyl binary, workspace and, for a write
key, the audit path. Use a separate read key whose forced command
omits the audit flag.

```sh
printf '%s\n' '{"kind":"write","content":"first revision\n"}' |
  veyl ssh-project mutate --project /home/user/ssh-project.json --path notes.txt
```

A write without `expected_sha256` creates only. Replacing an existing
file, editing text and patching require the exact current SHA-256.
Edit takes `target` and `replacement`. Patch takes `old` and `new`
and requires a unique match. Mutations return the new SHA-256. After
an uncertain transport result, inspect the current file and remote
audit before attempting another mutation.

## Gateway writer grants

Select a separate SSH identity with a server-side forced command scoped
to the same workspace and remote audit file. Place its private file in
`ssh-project-credentials`. Add the absolute path as
`write_identity_file`, include `write_audit` in the project's
`connection`, and put the separately approved client ID in `writers`
as well as `clients`. Give that client the explicit
`ssh_project_mutate` tool grant. This does not broaden an existing
reader grant.

Use `ssh_project_mutate` with `project_id`, `path` and the
same mutation object accepted by the CLI. Remove the writer assignment
to revoke access in existing sessions. Change remote key enrollment
separately with the host operator.

## OAuth family assignment

An operator can assign read access to one persistent Standard OAuth
family. Inspect a goal created by the intended connection with the
local goal CLI. Add its exact `oauth-job-v1-…` owner identifier to
`oauth_readers` on the approved project row. The client may discover,
read or inspect that project through `ssh_project`.

Add the same identifier separately to `oauth_writers` to authorize
`ssh_project_mutate`, using the project's independent writer key.
For `ssh_project_job`, assign the identifier under `job_clients`
to an independent endpoint, remote Standard client and dedicated key.
Reading, writing and running profiles are separate operator decisions.

The grant follows the current family through token refresh. A newly
authorized family needs its own assignment. Removing an assignment
or revoking the connection fences subsequent requests and withholds
results from affected in-flight calls. A mutation or job may already
have been admitted on the remote host. Inspect the remote audit or
reconcile the exact job request before retrying. The paired dashboard
shows OAuth enrollment counts without family identifiers.

## Durable job profiles over SSH

Use a dedicated SSH key with an OpenSSH forced command that pins the
Veyl executable, workspace, private policy and exact remote Standard
principal. The operator defines non-interactive job profiles in the
remote policy. Keep the policy, audit and signed job store outside the
workspace. Set up the remote account's systemd user manager with cgroup
v2 resource control and the verified `XDG_RUNTIME_DIR`. A job start
requires kernel isolation, CPU and memory ceilings, and a safe workspace.

The pinned forced command uses this shape:

```sh
/home/developer/bin/veyl ssh-project serve-jobs --workspace /home/developer/project --policy /home/developer/veyl-jobs/clients.json --client manuals-worker
```

For the standalone CLI, add `jobs` to the private project JSON.
Its fields are `identity_file`, `policy` and `client`. The SSH
job key is separate from the read and write keys.

```sh
printf '%s\n' '{"action":"start","profile":"check","request_id":"approved-check-01"}' |
  veyl ssh-project job --project /home/user/ssh-project.json
```

For managed gateway access, set `job_clients` on a catalog entry.
Map each local client ID to its separate SSH job connection object.
Keep the identity files in `ssh-project-credentials` and explicitly
grant `ssh_project_job` to each client. The tool takes `project_id`
and `job` (the same argument object accepted by the CLI).

Start a job with a stable `request_id`. Following an interrupted or
uncertain response, reconnect and query `status` with that original
identifier. Use the signed `job_id` to request bounded `logs` or
`cancel`. `list` supports the returned cursor. The existing job store
owns timeouts, cancellation and idempotent replay. Removing a job
grant fences future MCP calls. Existing work remains subject to its
configured deadline and the remote operator's recovery controls.
