//! Built-in MCP tool schemas. These documents are data, not execution grants.
//! Each request receives its own parsed tree so caller-specific amendments cannot
//! leak across clients. Keep policy and tool availability checks in the registry.

use super::Tool;

pub(super) fn document(tool: Tool) -> &'static str {
    match tool {
        Tool::ReadFile => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Read a UTF-8 text file relative to the configured allowed root (max 65536 bytes)",
  "inputSchema":{"additionalProperties":false,"properties":{"path":{"description":"Relative file path inside the configured root","type":"string"}},"required":["path"],"type":"object"},
  "name":"read_file"
}"#
        }
        Tool::CosRead => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,"readOnlyHint":true},
  "description":"Read numbered text ranges, directory entries, metadata or validated images from explicitly granted workspace paths. Supports bounded * ? ** globs.",
  "inputSchema":{"additionalProperties":false,"properties":{"end_line":{"maximum":100000000,"minimum":1,"type":"integer"},"max_bytes":{"maximum":524288,"minimum":1,"type":"integer"},"paths":{"items":{"maxLength":4096,"minLength":1,"type":"string"},"maxItems":20,"minItems":1,"type":"array"},"start_line":{"maximum":100000000,"minimum":1,"type":"integer"}},"required":["paths"],"type":"object"},
  "name":"read",
  "title":"Read files and folders"
}"#
        }
        Tool::CosFind => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,"readOnlyHint":true},
  "description":"Find names or matching text in an approved workspace without running caller commands. Bounded search with include/exclude filters.",
  "inputSchema":{"additionalProperties":false,"properties":{"case_sensitive":{"type":"boolean"},"exclude":{"items":{"maxLength":100,"minLength":1,"type":"string"},"maxItems":50,"type":"array"},"include":{"maxLength":200,"type":"string"},"max_results":{"maximum":500,"minimum":1,"type":"integer"},"mode":{"enum":["name","content"],"type":"string"},"path":{"maxLength":4096,"minLength":1,"type":"string"},"query":{"maxLength":1000,"type":"string"},"regex":{"type":"boolean"}},"required":["query"],"type":"object"},
  "name":"find",
  "title":"Find files or text"
}"#
        }
        Tool::ViewImage => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Inspect an explicitly granted workspace image (PNG, JPEG, GIF, WebP). Decodes a bounded first frame and returns a normalized PNG image. No URL access.",
  "inputSchema":{"additionalProperties":false,"properties":{"path":{"type":"string"}},"required":["path"],"type":"object"},
  "name":"view_image"
}"#
        }
        Tool::ProjectCheckpoint => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Capture bounded text paths (capture), raw bytes up to 64 MiB total (capture_binary), Git-tracked and nonignored files (capture_tree), or explicitly absent directory paths (capture_dirs). Preview and restore files or prune verified new empty directories bottom-up (prune_dirs), with a fresh guard and confirmation. recover_delete reverses interrupted file removal. preview_tree returns a batch revision, eligible new directories, and missing-subtree reconstruction plans; restore_tree requires that revision as expect and confirmation, then restores files and quarantines verified empty directories bottom-up. batch_status reads durable per-path receipts. Recover retained directories top-down with recover_batch_delete before previewing file undo; clear explicitly discards empty retained directories. reconstruct_subtree atomically reconstructs one proven-absent subtree using expect=plan_revision and confirmation; reconstruct_status inspects reconstruction receipts and live state; recover_reconstruction settles interrupted reconstruction/undo; undo_reconstruction quarantines an unchanged reconstructed subtree using expect=undo_revision and confirmation. Mutations require rewind_restore and write_file; clear requires rewind_clear. Never recursively delete files or modify Git state.",
  "inputSchema":{"additionalProperties":false,"properties":{"action":{"enum":["capture","capture_binary","capture_tree","capture_dirs","list","preview","restore","clear","recover_delete","prune_dirs","preview_tree","restore_tree","batch_status","recover_batch_delete","reconstruct_subtree","reconstruct_status","recover_reconstruction","undo_reconstruction"]},"checkpoint":{"type":"string"},"confirm":{"const":true,"type":"boolean"},"expect":{"type":"string"},"path":{"type":"string"},"paths":{"items":{"type":"string"},"maxItems":16,"minItems":1,"type":"array"},"request_id":{"maxLength":128,"type":"string"}},"required":["action"],"type":"object"},
  "name":"project_checkpoint"
}"#
        }
        Tool::BatchRead => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Run up to eight individually authorized native read-only calls in one request; no code, mutation, upstream or recursive calls. Stops on error or budget.",
  "inputSchema":{"additionalProperties":false,"properties":{"calls":{"items":{"additionalProperties":false,"properties":{"arguments":{"type":"object"},"name":{"type":"string"}},"required":["name","arguments"],"type":"object"},"maxItems":8,"minItems":1,"type":"array"}},"required":["calls"],"type":"object"},
  "name":"batch_read"
}"#
        }
        Tool::SshProject => r#"{
            "name": "ssh_project",
            "description": "Discover approved external SSH projects, or read a file, list a directory or inspect metadata in one project. No local path or connection overrides.",
            "inputSchema": {
                "type": "object", "additionalProperties": false, "required": ["operation"],
                "properties": {
                    "operation": {"type": "string", "enum": ["discover", "read", "list", "stat"]},
                    "project_id": {"type": "string", "maxLength": 32},
                    "path": {"type": "string", "maxLength": 2048}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }"#,
        Tool::SshProjectMutate => r#"{
          "name":"ssh_project_mutate",
          "description":"Create, edit or patch UTF-8 text in an explicitly writable SSH project. Updating existing files requires the current SHA-256. Inspect an uncertain result before retrying.",
          "inputSchema":{
            "type":"object","additionalProperties":false,"required":["project_id","path","mutation"],
            "properties":{
              "project_id":{"type":"string","pattern":"^[a-z0-9_-]{1,32}$"},
              "path":{"type":"string","minLength":1,"maxLength":2048},
              "mutation":{"oneOf":[
                {"type":"object","additionalProperties":false,"required":["kind","content"],
                 "properties":{"kind":{"const":"write"},"content":{"type":"string","maxLength":65536},
                   "expected_sha256":{"type":["string","null"],"pattern":"^[a-fA-F0-9]{64}$"}}},
                {"type":"object","additionalProperties":false,"required":["kind","expected_sha256","target","replacement"],
                 "properties":{"kind":{"const":"edit"},"expected_sha256":{"type":"string","pattern":"^[a-fA-F0-9]{64}$"},
                   "target":{"type":"string","minLength":1,"maxLength":65536},"replacement":{"type":"string","maxLength":65536}}},
                {"type":"object","additionalProperties":false,"required":["kind","expected_sha256","old","new"],
                 "properties":{"kind":{"const":"patch"},"expected_sha256":{"type":"string","pattern":"^[a-fA-F0-9]{64}$"},
                   "old":{"type":"string","minLength":1,"maxLength":65536},"new":{"type":"string","maxLength":65536}}}
              ]}
            }
          },
          "annotations":{"readOnlyHint":false,"destructiveHint":true,"idempotentHint":false,"openWorldHint":true}
        }"#,
        Tool::SshProjectJob => r#"{
          "name":"ssh_project_job",
          "description":"Start an operator-configured Standard SSH job profile or retrieve, list or cancel your existing remote jobs. Use the original request_id to reconcile an interrupted start.",
          "inputSchema":{
            "type":"object","additionalProperties":false,"required":["project_id","job"],
            "properties":{
              "project_id":{"type":"string","pattern":"^[a-z0-9_-]{1,32}$"},
              "job":{"oneOf":[
                {"type":"object","additionalProperties":false,"required":["action","profile","request_id"],
                 "properties":{"action":{"const":"start"},"profile":{"type":"string","pattern":"^[a-zA-Z0-9_-]{1,64}$"},"request_id":{"type":"string","pattern":"^[a-zA-Z0-9_-]{1,64}$"}}},
                {"type":"object","additionalProperties":false,"required":["action","job_id"],
                 "properties":{"action":{"enum":["status","cancel"]},"job_id":{"type":"string","pattern":"^[a-f0-9]{32}$"}}},
                {"type":"object","additionalProperties":false,"required":["action","request_id"],
                 "properties":{"action":{"const":"status"},"request_id":{"type":"string","pattern":"^[a-zA-Z0-9_-]{1,64}$"}}},
                {"type":"object","additionalProperties":false,"required":["action","job_id"],
                 "properties":{"action":{"const":"logs"},"job_id":{"type":"string","pattern":"^[a-f0-9]{32}$"},
                   "offset":{"type":"integer","minimum":0,"default":0},"max_bytes":{"type":"integer","minimum":1,"maximum":8192,"default":4096}}},
                {"type":"object","additionalProperties":false,"required":["action"],
                 "properties":{"action":{"const":"list"},"cursor":{"type":"string","pattern":"^[a-f0-9]{32}$"}}}
              ]}
            }
          },
          "annotations":{"readOnlyHint":false,"destructiveHint":true,"idempotentHint":false,"openWorldHint":true}
        }"#,
        Tool::WorkerInbox => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Discover your own assigned offers, inspect bounded metadata-only history for an exact goal, acquire the next authorized offer, poll, dispatch an operator-approved fixed profile, or acknowledge an exact task. No inherited owner authority.",
  "inputSchema":{"additionalProperties":false,"properties":{"action":{"enum":["discover","history","next","poll","dispatch","ack"]},"claim":{"maxLength":32,"minLength":32,"type":"string"},"goal_id":{"type":"string"},"result":{"maxLength":1024,"type":"string"},"sequence":{"minimum":1,"type":"integer"}},"required":["action"],"if":{"properties":{"action":{"enum":["poll","dispatch","ack"]}}},"then":{"required":["goal_id","sequence"]},"else":{"if":{"properties":{"action":{"const":"history"}}},"then":{"required":["goal_id"]}},"type":"object"},
  "name":"worker_inbox"
}"#
        }
        Tool::ReviewRun => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Run or reconcile an exact prepared independent review against a read-only pinned Git snapshot. No caller-supplied command.",
  "inputSchema":{"additionalProperties":false,"properties":{"goal_id":{"type":"string"},"request_id":{"maxLength":64,"minLength":64,"type":"string"}},"required":["goal_id","request_id"],"type":"object"},
  "name":"review_run"
}"#
        }
        Tool::SearchFiles => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,"readOnlyHint":true},
  "description":"Bounded literal path or UTF-8 content search in the configured workspace",
  "inputSchema":{"additionalProperties":false,"properties":{"content":{"type":"boolean"},"path":{"type":"string"},"query":{"type":"string"}},"required":["query"],"type":"object"},
  "name":"search_files"
}"#
        }
        Tool::GitInspect => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,"readOnlyHint":true},
  "description":"Inspect a Git checkout in a bounded read-only offline snapshot",
  "inputSchema":{"additionalProperties":false,"properties":{"operation":{"enum":["info","status","diff","history"]},"path":{"type":"string"}},"required":["operation"],"type":"object"},
  "name":"git_inspect"
}"#
        }
        Tool::SystemInfo => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,"readOnlyHint":true},
  "description":"Read Linux resource totals and workspace filesystem capacity",
  "inputSchema":{"additionalProperties":false,"type":"object"},
  "name":"system_info"
}"#
        }
        Tool::SystemInspect => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Read structured Linux subsystem status with bounded fixed read-only probes, including processes, network rates, GPU telemetry (without waking suspended hardware), Sway outputs/workspaces, audio devices and failed systemd units.",
  "inputSchema":{"additionalProperties":false,"properties":{"sections":{"items":{"enum":["resources","processes","gpu","storage","network","audio","bluetooth","desktop","sway","services"]},"maxItems":10,"minItems":1,"type":"array","uniqueItems":true}},"type":"object"},
  "name":"system_inspect"
}"#
        }
        Tool::ProjectContext => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Read bounded AGENTS.md, CLAUDE.md, README.md and project handoff documents within the granted workspace. No agent configuration or credential scanning.",
  "inputSchema":{"additionalProperties":false,"properties":{"max_bytes_per_file":{"maximum":16000,"minimum":1,"type":"integer"},"max_depth":{"maximum":3,"minimum":0,"type":"integer"},"path":{"type":"string"}},"type":"object"},
  "name":"project_context"
}"#
        }
        Tool::SystemContext => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Read explicitly named system documentation from a granted workspace containing the host configuration repository. No host context token or permission elevation.",
  "inputSchema":{"additionalProperties":false,"properties":{"docs":{"items":{"enum":["agents","current_state","philosophy","subsystem_map"]},"maxItems":4,"minItems":1,"type":"array","uniqueItems":true},"max_bytes_each":{"maximum":16000,"minimum":1,"type":"integer"},"max_bytes_per_file":{"maximum":16000,"minimum":1,"type":"integer"},"path":{"type":"string"}},"type":"object"},
  "name":"system_context"
}"#
        }
        Tool::LoadPathRules => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Match .claude/rules/*.md YAML paths frontmatter globs against a target path inside the approved workspace",
  "inputSchema":{"additionalProperties":false,"properties":{"path":{"type":"string"}},"required":["path"],"type":"object"},
  "name":"load_path_rules"
}"#
        }
        Tool::Remember => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Append a bounded note to workspace cross-session auto memory (.veyl-memory/MEMORY.md)",
  "inputSchema":{"additionalProperties":false,"properties":{"note":{"maxLength":2000,"minLength":1,"type":"string"}},"required":["note"],"type":"object"},
  "name":"remember"
}"#
        }
        Tool::ChezmoiInspect => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Read-only chezmoi ownership and generated-header check for an approved path. Never runs chezmoi apply or edits files.",
  "inputSchema":{"additionalProperties":false,"properties":{"path":{"type":"string"}},"required":["path"],"type":"object"},
  "name":"chezmoi_inspect"
}"#
        }
        Tool::ProjectSkillsList => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"List project skills under .agents/skills, .claude/skills, or .veyl/skills in the granted workspace; report searched scopes",
  "inputSchema":{"additionalProperties":false,"type":"object"},
  "name":"list_skills"
}"#
        }
        Tool::ProjectSkillLoad => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Load instructions for one workspace skill listed by list_skills without executing it",
  "inputSchema":{"additionalProperties":false,"properties":{"max_bytes":{"default":65536,"maximum":200000,"minimum":1,"type":"integer"},"name":{"type":"string"}},"required":["name"],"type":"object"},
  "name":"load_skill"
}"#
        }
        Tool::ServiceStatus => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,"readOnlyHint":true},
  "description":"Inspect the Veyl systemd user unit",
  "inputSchema":{"additionalProperties":false,"type":"object"},
  "name":"service_status"
}"#
        }
        Tool::WriteFile => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Atomically write up to 65536 bytes of UTF-8 within the allowed root",
  "inputSchema":{"additionalProperties":false,"properties":{"content":{"type":"string"},"overwrite":{"default":false,"type":"boolean"},"path":{"type":"string"}},"required":["path","content"],"type":"object"},
  "name":"write_file"
}"#
        }
        Tool::ApplyPatch => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Replace one exact text occurrence in a UTF-8 file guarded by its SHA-256",
  "inputSchema":{"additionalProperties":false,"properties":{"expected_sha256":{"pattern":"^[a-fA-F0-9]{64}$","type":"string"},"new":{"type":"string"},"old":{"minLength":1,"type":"string"},"path":{"type":"string"}},"required":["path","expected_sha256","old","new"],"type":"object"},
  "name":"apply_patch"
}"#
        }
        Tool::CosApplyPatch => {
            r#"{
  "annotations":{"destructiveHint":true,"idempotentHint":false,"openWorldHint":false,"readOnlyHint":false},
  "description":"Apply a bounded multi-file patch. All hunks are verified before atomic per-file publication. Requires explicit cos_apply_patch and per-operation grants.",
  "inputSchema":{"additionalProperties":false,"properties":{"patch":{"type":"string"}},"required":["patch"],"type":"object"},
  "name":"cos_apply_patch"
}"#
        }
        Tool::RunCommand => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Run a configured command for up to two seconds and return its outcome",
  "inputSchema":{"additionalProperties":false,"oneOf":[{"required":["profile"]},{"required":["argv"]}],"properties":{"argv":{"items":{"maxLength":1024,"type":"string"},"maxItems":33,"minItems":1,"type":"array"},"profile":{"type":"string"}},"required":[],"type":"object"},
  "name":"run_command"
}"#
        }
        Tool::StartJob => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Start a configured job profile in the client's root",
  "inputSchema":{"additionalProperties":false,"properties":{"profile":{"type":"string"},"request_id":{"description":"Optional client-assigned deduplication key","type":"string"}},"required":["profile"],"type":"object"},
  "name":"start_job"
}"#
        }
        Tool::JobStart => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Start a configured job profile in the client's root",
  "inputSchema":{"additionalProperties":false,"properties":{"profile":{"type":"string"},"request_id":{"description":"Optional client-assigned deduplication key","type":"string"}},"required":["profile"],"type":"object"},
  "name":"job_start"
}"#
        }
        Tool::JobStatus => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
   "description":"Get the current receipt for an owned job. Supply exactly one job_id or original request_id. If no retained receipt is found, inspect actual effects before retrying.",
  "inputSchema":{"additionalProperties":false,"properties":{"job_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"request_id":{"description":"Original client-assigned deduplication key","pattern":"^[A-Za-z0-9_-]{1,64}$","type":"string"}},"required":[],"type":"object"},
  "name":"job_status"
}"#
        }
        Tool::JobLogs => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Read bounded logs for an owned job. For incremental reads, advance stdout_offset and stderr_offset independently using next_stdout_offset and next_stderr_offset.",
  "inputSchema":{"additionalProperties":false,"properties":{"encoding":{"default":"utf8","enum":["utf8","base64"],"type":"string"},"job_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"max_bytes":{"default":4096,"maximum":65536,"minimum":0,"type":"integer"},"offset":{"description":"Legacy shared byte offset; do not combine with independent offsets","minimum":0,"type":"integer"},"stderr_offset":{"description":"Stderr byte offset; defaults to zero","minimum":0,"type":"integer"},"stdout_offset":{"description":"Stdout byte offset; defaults to zero","minimum":0,"type":"integer"},"tail":{"default":false,"description":"Read terminal suffix of an opt-in head_tail job, without cursors","type":"boolean"}},"required":["job_id"],"type":"object"},
  "name":"job_logs"
}"#
        }
        Tool::CancelJob => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Request cancellation of an owned job",
  "inputSchema":{"additionalProperties":false,"properties":{"job_id":{"pattern":"^[0-9a-f]{32}$","type":"string"}},"required":["job_id"],"type":"object"},
  "name":"cancel_job"
}"#
        }
        Tool::JobCancel => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Request cancellation of an owned job",
  "inputSchema":{"additionalProperties":false,"properties":{"job_id":{"pattern":"^[0-9a-f]{32}$","type":"string"}},"required":["job_id"],"type":"object"},
  "name":"job_cancel"
}"#
        }
        Tool::ListJobs => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"List owned jobs with an optional continuation cursor",
  "inputSchema":{"additionalProperties":false,"properties":{"cursor":{"pattern":"^[0-9a-f]{32}$","type":"string"}},"required":[],"type":"object"},
  "name":"list_jobs"
}"#
        }
        Tool::SkillsList => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"List authorized, enabled packages in the configured operator catalog, with discovery scope and exclusion counts",
  "inputSchema":{"additionalProperties":false,"type":"object"},
  "name":"skills_list"
}"#
        }
        Tool::SkillsRead => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Read an authorized instruction package or a pinned managed text resource without executing it",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"type":"string"},"path":{"type":"string","maxLength":1024}},"required":["name"],"type":"object"},
  "name":"skills_read"
}"#
        }
        Tool::SkillsValidate => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Validate granted operator skills and workspace project skills without executing anything",
  "inputSchema":{"additionalProperties":false,"type":"object"},
  "name":"skills_validate"
}"#
        }
        Tool::ExtensionsList => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Inspect granted extensions, skills, and upstream server metadata without executing providers",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"query":{"maxLength":128,"type":"string"},"scope":{"enum":["user","project"],"type":"string"}},"type":"object"},
  "name":"extensions_list"
}"#
        }
        Tool::ExtensionsInfo => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Inspect granted extensions, skills, and upstream server metadata without executing providers",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"query":{"maxLength":128,"type":"string"},"scope":{"enum":["user","project"],"type":"string"}},"type":"object"},
  "name":"extensions_info"
}"#
        }
        Tool::ExtensionsSearch => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Search the bundled, metadata-verified integration catalog offline without executing providers",
  "inputSchema":{"additionalProperties":false,"properties":{"category":{"maxLength":80,"type":"string"},"limit":{"default":20,"maximum":50,"minimum":1,"type":"integer"},"query":{"maxLength":128,"type":"string"},"type":{"enum":["mcp","skill","tool"],"type":"string"}},"type":"object"},
  "name":"extensions_search"
}"#
        }
        Tool::ExtensionsProposeAdd => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Create an inert operator-review request. Does not download, install, approve, sign, enable, or execute code.",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"provider_fingerprint":{"pattern":"^[a-f0-9]{64}$","type":"string"},"scope":{"default":"project","enum":["user","project"],"type":"string"},"selection":{"items":{"maxLength":128,"type":"string"},"maxItems":64,"type":"array"},"source":{"maxLength":2048,"type":"string"}},"required":["source"],"type":"object"},
  "name":"extensions_propose_add"
}"#
        }
        Tool::ExtensionsProposeRemove => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Create an inert operator-review request. Does not download, install, approve, sign, enable, or execute code.",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"provider_fingerprint":{"pattern":"^[a-f0-9]{64}$","type":"string"},"scope":{"default":"project","enum":["user","project"],"type":"string"},"selection":{"items":{"maxLength":128,"type":"string"},"maxItems":64,"type":"array"},"source":{"maxLength":2048,"type":"string"}},"required":["name"],"type":"object"},
  "name":"extensions_propose_remove"
}"#
        }
        Tool::McpList => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Passively list granted upstream MCP server configuration metadata without connecting",
  "inputSchema":{"additionalProperties":false,"type":"object"},
  "name":"mcp_list"
}"#
        }
        Tool::McpInfo => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Inspect redacted configuration summary and SHA-256 provider_fingerprint for a granted upstream server",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"}},"required":["name"],"type":"object"},
  "name":"mcp_info"
}"#
        }
        Tool::McpStatus => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Passively list granted upstream MCP server configuration metadata without connecting",
  "inputSchema":{"additionalProperties":false,"type":"object"},
  "name":"mcp_status"
}"#
        }
        Tool::McpTest => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Probe a granted upstream MCP server cleanly, bound to provider_fingerprint from mcp_info",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"provider_fingerprint":{"pattern":"^[a-f0-9]{64}$","type":"string"}},"required":["name","provider_fingerprint"],"type":"object"},
  "name":"mcp_test"
}"#
        }
        Tool::McpProposeAdd => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Create an inert operator-review request. Does not download, install, approve, sign, enable, or execute code.",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"provider_fingerprint":{"pattern":"^[a-f0-9]{64}$","type":"string"},"scope":{"default":"project","enum":["user","project"],"type":"string"},"selection":{"items":{"maxLength":128,"type":"string"},"maxItems":64,"type":"array"},"source":{"maxLength":2048,"type":"string"}},"required":["source"],"type":"object"},
  "name":"mcp_propose_add"
}"#
        }
        Tool::McpProposeUpdate => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Create an inert operator-review request. Does not download, install, approve, sign, enable, or execute code.",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"provider_fingerprint":{"pattern":"^[a-f0-9]{64}$","type":"string"},"scope":{"default":"project","enum":["user","project"],"type":"string"},"selection":{"items":{"maxLength":128,"type":"string"},"maxItems":64,"type":"array"},"source":{"maxLength":2048,"type":"string"}},"required":["name"],"type":"object"},
  "name":"mcp_propose_update"
}"#
        }
        Tool::McpProposeRemove => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Create an inert operator-review request. Does not download, install, approve, sign, enable, or execute code.",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"provider_fingerprint":{"pattern":"^[a-f0-9]{64}$","type":"string"},"scope":{"default":"project","enum":["user","project"],"type":"string"},"selection":{"items":{"maxLength":128,"type":"string"},"maxItems":64,"type":"array"},"source":{"maxLength":2048,"type":"string"}},"required":["name"],"type":"object"},
  "name":"mcp_propose_remove"
}"#
        }
        Tool::McpProposeDisable => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Create an inert operator-review request. Does not download, install, approve, sign, enable, or execute code.",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"provider_fingerprint":{"pattern":"^[a-f0-9]{64}$","type":"string"},"scope":{"default":"project","enum":["user","project"],"type":"string"},"selection":{"items":{"maxLength":128,"type":"string"},"maxItems":64,"type":"array"},"source":{"maxLength":2048,"type":"string"}},"required":["name"],"type":"object"},
  "name":"mcp_propose_disable"
}"#
        }
        Tool::SkillsProposeAdd => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Create an inert operator-review request. Does not download, install, approve, sign, enable, or execute code.",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"provider_fingerprint":{"pattern":"^[a-f0-9]{64}$","type":"string"},"scope":{"default":"project","enum":["user","project"],"type":"string"},"selection":{"items":{"maxLength":128,"type":"string"},"maxItems":64,"type":"array"},"source":{"maxLength":2048,"type":"string"}},"required":["source"],"type":"object"},
  "name":"skills_propose_add"
}"#
        }
        Tool::SkillsProposeRemove => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Create an inert operator-review request. Does not download, install, approve, sign, enable, or execute code.",
  "inputSchema":{"additionalProperties":false,"properties":{"name":{"maxLength":128,"type":"string"},"provider_fingerprint":{"pattern":"^[a-f0-9]{64}$","type":"string"},"scope":{"default":"project","enum":["user","project"],"type":"string"},"selection":{"items":{"maxLength":128,"type":"string"},"maxItems":64,"type":"array"},"source":{"maxLength":2048,"type":"string"}},"required":["name"],"type":"object"},
  "name":"skills_propose_remove"
}"#
        }
        Tool::UpstreamsList => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,"readOnlyHint":true},
  "description":"List granted upstream MCP servers",
  "inputSchema":{"additionalProperties":false,"type":"object"},
  "name":"mcp_servers_list"
}"#
        }
        Tool::UpstreamsCall => {
            r#"{
  "annotations":{"destructiveHint":true,"idempotentHint":false,"openWorldHint":true,"readOnlyHint":false},
  "description":"Invoke a discovered and granted namespaced upstream tool",
  "inputSchema":{"additionalProperties":false,"properties":{"arguments":{"type":"object"},"name":{"type":"string"}},"required":["name"],"type":"object"},
  "name":"mcp_servers_call"
}"#
        }
        Tool::ListDirectory => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"List files and subdirectories with type, size, and modification timestamps",
  "inputSchema":{"additionalProperties":false,"properties":{"max_items":{"default":200,"type":"integer"},"path":{"description":"Relative directory path (default: current workspace)","type":"string"},"recursive":{"default":false,"type":"boolean"},"show_hidden":{"default":false,"type":"boolean"}},"type":"object"},
  "name":"list_directory"
}"#
        }
        Tool::DirectoryTree => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Get recursive directory structure as a nested JSON tree",
  "inputSchema":{"additionalProperties":false,"properties":{"max_depth":{"default":4,"maximum":10,"type":"integer"},"path":{"description":"Relative directory path (default: current workspace)","type":"string"}},"type":"object"},
  "name":"directory_tree"
}"#
        }
        Tool::FileInfo => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Get detailed metadata for a file or directory (size, permissions, mtime, sha256)",
  "inputSchema":{"additionalProperties":false,"properties":{"path":{"description":"Relative file or directory path","type":"string"}},"required":["path"],"type":"object"},
  "name":"file_info"
}"#
        }
        Tool::EditFile => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Edit one file atomically. For one replacement send path, target and replacement. For a batch send path and edits, an array of 1–64 objects with old_text and new_text. Edits apply in order to the result of the previous edit. Use an empty replacement or new_text to delete a match. Each match must be unique unless replace_all is true.",
  "inputSchema":{"additionalProperties":false,"oneOf":[{"not":{"required":["edits"]},"required":["target","replacement"]},{"not":{"anyOf":[{"required":["target"]},{"required":["replacement"]},{"required":["replace_all"]}]},"required":["edits"]}],"properties":{"dry_run":{"default":false,"description":"Preview the resulting checksum without writing the file","type":"boolean"},"edits":{"description":"Ordered batch. Omit top-level target, replacement and replace_all.","items":{"additionalProperties":false,"properties":{"new_text":{"description":"Replacement text. Empty deletes the match.","type":"string"},"old_text":{"description":"Exact existing text including whitespace","minLength":1,"type":"string"},"replace_all":{"default":false,"type":"boolean"}},"required":["old_text","new_text"],"type":"object"},"maxItems":64,"minItems":1,"type":"array"},"expected_sha256":{"description":"Optional SHA-256 of the original file. An edit fails if it differs.","pattern":"^[0-9a-fA-F]{64}$","type":"string"},"path":{"description":"File path within current scope","type":"string"},"replace_all":{"default":false,"type":"boolean"},"replacement":{"description":"Single-edit replacement. Empty deletes the match.","type":"string"},"target":{"description":"Single-edit exact text to match, including whitespace","minLength":1,"type":"string"}},"required":["path"],"type":"object"},
  "name":"edit_file"
}"#
        }
        Tool::CreateDirectory => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Create a directory and any necessary parent directories",
  "inputSchema":{"additionalProperties":false,"properties":{"path":{"description":"Directory path to create","type":"string"}},"required":["path"],"type":"object"},
  "name":"create_directory"
}"#
        }
        Tool::ExecCommand => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Start a mode-confined supervised command; return status and bounded output, or a durable job ID for continued polling",
  "inputSchema":{"additionalProperties":false,"properties":{"argv":{"items":{"type":"string"},"type":"array"},"command":{"description":"Shell command line to execute","type":"string"},"cwd":{"description":"Working directory relative to root","type":"string"},"request_id":{"description":"Optional client-scoped deduplication key","type":"string"},"timeout_seconds":{"default":30,"maximum":300,"minimum":1,"type":"integer"}},"required":[],"type":"object"},
  "name":"exec_command"
}"#
        }
        Tool::CosExecCommand => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Run a separately granted, ephemeral command in a confined Linux workspace. Running output yields an owner-bound session ID; use write_stdin to poll or send PTY input.",
  "inputSchema":{"additionalProperties":false,"oneOf":[{"required":["cmd"]},{"required":["cmds"]}],"properties":{"cmd":{"type":"string"},"cmds":{"items":{"type":"string"},"maxItems":20,"minItems":1,"type":"array"},"login":{"type":"boolean"},"max_output_tokens":{"maximum":4294967295,"minimum":0,"type":"integer"},"shell":{"type":"string"},"tty":{"type":"boolean"},"workdir":{"type":"string"},"yield_time_ms":{"maximum":4294967295,"minimum":0,"type":"integer"}},"type":"object"},
  "name":"cos_exec_command",
  "outputSchema":{"additionalProperties":false,"properties":{"chunk_id":{"type":"string"},"exit_code":{"type":"integer"},"git_integrity":{"type":"string"},"output":{"type":"string"},"output_omitted_bytes":{"type":"integer"},"output_truncated":{"type":"boolean"},"session_id":{"type":"integer"},"signal":{"type":["integer","null"]},"stderr":{"type":"string"},"stderr_truncated":{"type":"boolean"},"stdout":{"type":"string"},"stdout_truncated":{"type":"boolean"},"supplemental_context":{"type":"string"},"termination_reason":{"type":"string"},"wall_time_seconds":{"type":"number"}},"required":["wall_time_seconds","output"],"type":"object"}
}"#
        }
        Tool::CosWriteStdin => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Poll an owned ephemeral command session, send PTY input, or cancel it with Ctrl-C.",
  "inputSchema":{"additionalProperties":false,"properties":{"chars":{"type":"string"},"max_output_tokens":{"maximum":4294967295,"minimum":0,"type":"integer"},"session_id":{"maximum":2147483647,"minimum":-2147483648,"type":"integer"},"yield_time_ms":{"maximum":4294967295,"minimum":0,"type":"integer"}},"required":["session_id"],"type":"object"},
  "name":"cos_write_stdin",
  "outputSchema":{"additionalProperties":false,"properties":{"chunk_id":{"type":"string"},"exit_code":{"type":"integer"},"git_integrity":{"type":"string"},"output":{"type":"string"},"output_omitted_bytes":{"type":"integer"},"output_truncated":{"type":"boolean"},"session_id":{"type":"integer"},"signal":{"type":["integer","null"]},"stderr":{"type":"string"},"stderr_truncated":{"type":"boolean"},"stdout":{"type":"string"},"stdout_truncated":{"type":"boolean"},"supplemental_context":{"type":"string"},"termination_reason":{"type":"string"},"wall_time_seconds":{"type":"number"}},"required":["wall_time_seconds","output"],"type":"object"}
}"#
        }
        Tool::CosUpdatePlan => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,"readOnlyHint":false},
  "description":"Replace the complete plan of the authenticated provider session. At most one step may be in progress.",
  "inputSchema":{"additionalProperties":false,"properties":{"explanation":{"maxLength":1000,"type":"string"},"plan":{"items":{"additionalProperties":false,"properties":{"details":{"maxLength":2000,"type":"string"},"status":{"enum":["pending","in_progress","completed"]},"step":{"maxLength":160,"minLength":1,"type":"string"}},"required":["step","status"],"type":"object"},"maxItems":12,"type":"array"}},"required":["plan"],"type":"object"},
  "name":"update_plan"
}"#
        }
        Tool::CosSessionFinish => {
            r#"{
  "annotations":{"destructiveHint":false,"openWorldHint":false,"readOnlyHint":false},
  "description":"Finish the authenticated provider session and stop its ephemeral commands. Further mutations are denied.",
  "inputSchema":{"additionalProperties":false,"properties":{"summary":{"maxLength":1000,"minLength":1,"type":"string"}},"required":["summary"],"type":"object"},
  "name":"session_finish"
}"#
        }
        Tool::CosUsage => {
            r#"{
  "annotations":{"destructiveHint":false,"openWorldHint":false,"readOnlyHint":true},
  "description":"Report locally observed signed tool-call counts and JSON bytes, not provider tokens or quota.",
  "inputSchema":{"additionalProperties":false,"properties":{},"type":"object"},
  "name":"usage"
}"#
        }
        Tool::CosAgents => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":false,"openWorldHint":true,"readOnlyHint":false},
  "description":"Manage independent CoS worker sessions (spawn, message, status, finish). Workers keep reusable identities across sleep/wake until the 400,000-token context ceiling. No credential delegation or foreign access.",
  "inputSchema":{"additionalProperties":false,"properties":{"action":{"enum":["spawn","message","status","finish"],"type":"string"},"context":{"maxLength":4000,"type":"string"},"messages":{"items":{"additionalProperties":false,"properties":{"label":{"maxLength":60,"minLength":1,"type":"string"},"text":{"maxLength":4000,"minLength":1,"type":"string"},"to":{"maxLength":40,"minLength":1,"type":"string"}},"required":["to","text"],"type":"object"},"maxItems":16,"minItems":1,"type":"array"},"result":{"maxLength":4000,"minLength":1,"type":"string"},"run_id":{"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$","type":"string"},"target_run_id":{"maxLength":36,"minLength":1,"type":"string"},"text":{"maxLength":4000,"minLength":1,"type":"string"},"to":{"maxLength":40,"minLength":1,"type":"string"},"workers":{"items":{"additionalProperties":false,"properties":{"label":{"maxLength":60,"type":"string"},"model":{"maxLength":80,"pattern":"^[A-Za-z0-9._-]{1,80}$","type":"string"},"reasoning_effort":{"enum":["pro","none","minimal","low","medium","high","xhigh","max","ultra"],"type":"string"},"task":{"maxLength":4000,"minLength":1,"type":"string"}},"required":["task"],"type":"object"},"maxItems":8,"minItems":1,"type":"array"}},"required":["action"],"type":"object"},
  "name":"agents"
}"#
        }
        Tool::CosCodeMode => {
            r#"{
  "annotations":{"destructiveHint":true,"idempotentHint":false,"openWorldHint":false,"readOnlyHint":false},
  "description":"Execute a finite native structured program, not JavaScript. Only independently granted read_file/write_file, literal paths, previous zero-based step text references and optional equality condition. No processes, nesting, terminal tools or network. Signed provider turn required.",
  "inputSchema":{"additionalProperties":false,"properties":{"steps":{"items":{"additionalProperties":false,"properties":{"arguments":{"additionalProperties":false,"properties":{"content":{"oneOf":[{"type":"string"},{"additionalProperties":false,"properties":{"step":{"maximum":31,"minimum":0,"type":"integer"}},"required":["step"],"type":"object"}]},"overwrite":{"type":"boolean"},"path":{"maxLength":1024,"type":"string"}},"required":["path"],"type":"object"},"tool":{"enum":["read_file","write_file"]},"when":{"additionalProperties":false,"properties":{"equals":{"type":"string"},"step":{"maximum":31,"minimum":0,"type":"integer"}},"required":["step","equals"],"type":"object"}},"required":["tool","arguments"],"type":"object"},"maxItems":32,"minItems":1,"type":"array"},"timeout_ms":{"default":20000,"maximum":20000,"minimum":1,"type":"integer"}},"required":["steps"],"type":"object"},
  "name":"exec"
}"#
        }
        Tool::CosAskUser => {
            r#"{
  "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false,"readOnlyHint":false},
  "description":"Record an inert human request. Only the local operator may decide it; never executes a command.",
  "inputSchema":{"additionalProperties":false,"properties":{"command":{"maxLength":8192,"minLength":1,"type":"string"},"constraints":{"maxLength":300,"type":"string"},"expected":{"items":{"maxLength":500,"type":"string"},"maxItems":10,"type":"array"},"purpose":{"maxLength":300,"minLength":1,"type":"string"},"timeout_seconds":{"default":3600,"maximum":86400,"minimum":1,"type":"integer"},"workdir":{"maxLength":500,"type":"string"}},"required":["command","purpose"],"type":"object"},
  "name":"ask_user_to_run"
}"#
        }
        Tool::CosUserRequestStatus => {
            r#"{
  "annotations":{"destructiveHint":false,"openWorldHint":false,"readOnlyHint":true},
  "description":"Inspect an owned request and expected-file existence, size and mtime only; never reads contents.",
  "inputSchema":{"additionalProperties":false,"properties":{"id":{"pattern":"^ur_[0-9a-f]{12}$","type":"string"}},"required":["id"],"type":"object"},
  "name":"user_request_status"
}"#
        }
        Tool::CosSaveImage => {
            r#"{
  "annotations":{"destructiveHint":true,"idempotentHint":false,"openWorldHint":false,"readOnlyHint":false},
  "description":"Save an original generated PNG, JPEG or WebP from this signed provider chat. Keep the chat open with the image rendered and the local companion attached. Count back from newest with nth, default 1. A missing extension is inferred; a supplied extension must match. Generated exports never replace files. Alternatively pass base64 data or source_path for the legacy 512 KiB PNG export. Optional expected_sha256 binds the exact bytes.",
  "inputSchema":{"additionalProperties":false,"oneOf":[{"required":["data"],"not":{"anyOf":[{"required":["source_path"]},{"required":["nth"]}]}},{"required":["source_path"],"not":{"anyOf":[{"required":["data"]},{"required":["nth"]}]}},{"not":{"anyOf":[{"required":["data"]},{"required":["source_path"]}]}}],"properties":{"data":{"maxLength":699052,"type":"string"},"expected_sha256":{"pattern":"^[0-9a-f]{64}$","type":"string"},"nth":{"description":"Newest generated image is 1, previous is 2","type":"integer","minimum":1,"maximum":100,"default":1},"overwrite":{"default":false,"type":"boolean","description":"Only applies to data and source_path exports"},"path":{"maxLength":1024,"type":"string"},"source_path":{"maxLength":1024,"type":"string"}},"required":["path"],"type":"object"},
  "name":"save_image"
}"#
        }
        Tool::JobWait => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Wait for a job to reach completion without busy-polling",
  "inputSchema":{"additionalProperties":false,"properties":{"job_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"timeout_seconds":{"default":10,"maximum":60,"type":"integer"}},"required":["job_id"],"type":"object"},
  "name":"job_wait"
}"#
        }
        Tool::TaskRun => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Start a mode-confined durable task with an optional deduplication key; use job_status, job_wait, job_logs or job_cancel to continue",
  "inputSchema":{"additionalProperties":false,"oneOf":[{"required":["command"]},{"required":["argv"]}],"properties":{"argv":{"items":{"type":"string"},"minItems":1,"type":"array"},"command":{"description":"Nonblank command line to execute","minLength":1,"type":"string"},"cpu_percent":{"maximum":1600,"minimum":10,"type":"integer"},"cwd":{"description":"Working directory relative to root","type":"string"},"ephemeral_worktree":{"default":false,"description":"Run the task in a disposable isolated Git worktree","type":"boolean"},"head_tail":{"default":false,"description":"Reserve up to 4096 bytes within the stream cap for a terminal suffix; use job_logs tail=true","type":"boolean"},"max_output_bytes":{"maximum":16777216,"minimum":1,"type":"integer"},"memory_bytes":{"maximum":17179869184,"minimum":16777216,"type":"integer"},"request_id":{"description":"Client-assigned deduplication key","type":"string"},"timeout_seconds":{"default":120,"maximum":300,"minimum":1,"type":"integer"},"wait_seconds":{"default":15,"description":"Requested wait before returning a durable job ID. Local calls wait at most 20 seconds.","maximum":60,"minimum":0,"type":"integer"}},"required":[],"type":"object"},
  "name":"task_run"
}"#
        }
        Tool::ProcessStart => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Start an explicitly approved persistent pipe or PTY session. Use process_input, job_status, job_logs and job_cancel with the returned job_id.",
  "inputSchema":{"additionalProperties":false,"properties":{"profile":{"type":"string"},"request_id":{"type":"string"},"timeout_seconds":{"maximum":300,"minimum":1,"type":"integer"}},"required":["profile"],"type":"object"},
  "name":"process_start"
}"#
        }
        Tool::ProcessInput => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Send up to 4096 UTF-8 bytes or EOF (PTY hangup) with the current sequence. Supply job_id alone to query the sequence after reconnect or uncertain delivery.",
  "inputSchema":{"additionalProperties":false,"properties":{"data":{"maxLength":4096,"minLength":1,"type":"string"},"eof":{"const":true,"type":"boolean"},"job_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"sequence":{"minimum":0,"type":"integer"}},"required":["job_id"],"type":"object"},
  "name":"process_input"
}"#
        }
        Tool::ProcessResize => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Resize an owned PTY session.",
  "inputSchema":{"additionalProperties":false,"properties":{"cols":{"maximum":512,"minimum":1,"type":"integer"},"job_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"rows":{"maximum":512,"minimum":1,"type":"integer"}},"required":["job_id","rows","cols"],"type":"object"},
  "name":"process_resize"
}"#
        }
        Tool::ShellStatus => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Inspect owned persistent process sessions.",
  "inputSchema":{"additionalProperties":false,"properties":{"job_id":{"pattern":"^[0-9a-f]{32}$","type":"string"}},"required":[],"type":"object"},
  "name":"shell_status"
}"#
        }
        Tool::ShellReset => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Cancel an owned persistent process session and start one fresh instance of its original profile.",
  "inputSchema":{"additionalProperties":false,"properties":{"job_id":{"pattern":"^[0-9a-f]{32}$","type":"string"}},"required":["job_id"],"type":"object"},
  "name":"shell_reset"
}"#
        }
        Tool::GitStatus => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Show structured git working tree status within an approved workspace",
  "inputSchema":{"additionalProperties":false,"properties":{"path":{"type":"string"}},"type":"object"},
  "name":"git_status"
}"#
        }
        Tool::GitDiff => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Show unstaged or staged git diff within an approved workspace",
  "inputSchema":{"additionalProperties":false,"properties":{"file":{"type":"string"},"path":{"type":"string"},"staged":{"default":false,"type":"boolean"}},"type":"object"},
  "name":"git_diff"
}"#
        }
        Tool::GitLog => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Show recent git commit history within an approved workspace",
  "inputSchema":{"additionalProperties":false,"properties":{"count":{"default":10,"maximum":500,"minimum":1,"type":"integer"},"path":{"type":"string"}},"type":"object"},
  "name":"git_log"
}"#
        }
        Tool::GitAdd => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Stage files for commit inside an approved repository",
  "inputSchema":{"additionalProperties":false,"properties":{"all":{"default":true,"type":"boolean"},"files":{"items":{"type":"string"},"maxItems":64,"type":"array"},"path":{"type":"string"}},"type":"object"},
  "name":"git_add"
}"#
        }
        Tool::GitCommit => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Create a local commit inside an approved repository",
  "inputSchema":{"additionalProperties":false,"properties":{"message":{"maxLength":8192,"minLength":1,"type":"string"},"path":{"type":"string"},"stage_all":{"default":true,"type":"boolean"}},"required":["message"],"type":"object"},
  "name":"git_commit"
}"#
        }
        Tool::GitBranch => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"List, create, or switch local git branches",
  "inputSchema":{"additionalProperties":false,"properties":{"action":{"default":"list","enum":["list","create","switch","create-and-switch"],"type":"string"},"name":{"type":"string"},"path":{"type":"string"}},"type":"object"},
  "name":"git_branch"
}"#
        }
        Tool::GitCheckout => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Switch the local repository to an existing branch",
  "inputSchema":{"additionalProperties":false,"properties":{"branch":{"type":"string"},"path":{"type":"string"}},"required":["branch"],"type":"object"},
  "name":"git_checkout"
}"#
        }
        Tool::GitRestore => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Restore tracked files to HEAD or a revision (requires confirm=true)",
  "inputSchema":{"additionalProperties":false,"properties":{"confirm":{"type":"boolean"},"files":{"items":{"type":"string"},"maxItems":64,"minItems":1,"type":"array"},"path":{"type":"string"},"source":{"default":"HEAD","type":"string"}},"required":["files"],"type":"object"},
  "name":"git_restore"
}"#
        }
        Tool::GitStash => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"List, push, pop, or apply git stash entries",
  "inputSchema":{"additionalProperties":false,"properties":{"action":{"default":"list","enum":["list","push","pop","apply"],"type":"string"},"message":{"type":"string"},"path":{"type":"string"}},"type":"object"},
  "name":"git_stash"
}"#
        }
        Tool::GitReset => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Move HEAD cleanly (hard mode discards working changes and requires confirm=true)",
  "inputSchema":{"additionalProperties":false,"properties":{"confirm":{"type":"boolean"},"mode":{"default":"mixed","enum":["soft","mixed","hard"],"type":"string"},"path":{"type":"string"},"ref":{"default":"HEAD","type":"string"}},"type":"object"},
  "name":"git_reset"
}"#
        }
        Tool::GitPull => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Pull updates from a configured remote (requires YOLO mode and confirm=true)",
  "inputSchema":{"additionalProperties":false,"properties":{"branch":{"type":"string"},"confirm":{"type":"boolean"},"path":{"type":"string"},"remote":{"default":"origin","type":"string"}},"type":"object"},
  "name":"git_pull"
}"#
        }
        Tool::GitPush => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Push local commits to a configured remote (requires YOLO mode and confirm=true)",
  "inputSchema":{"additionalProperties":false,"properties":{"branch":{"type":"string"},"confirm":{"type":"boolean"},"path":{"type":"string"},"remote":{"default":"origin","type":"string"},"set_upstream":{"default":false,"type":"boolean"}},"type":"object"},
  "name":"git_push"
}"#
        }
        Tool::Rewind => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"List or preview owned TimeShift file snapshots. Use inventory without a path (or with . or the exact approved root) to list active checkpoints for the approved workspace. An existing descendant directory filters the results. An existing regular file path retains workspace-wide inventory for compatibility. Counts are for the entire owner store. List/status return up to 256 entries; use next_cursor as cursor to continue. Other actions require an explicit file path. Explicit grant enables snapshots before native writes and patches.",
  "inputSchema":{"additionalProperties":false,"properties":{"action":{"enum":["list","status","preview","inventory"]},"checkpoint":{"type":"string"},"path":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":256},"cursor":{"type":"string"}},"required":["action"],"if":{"properties":{"action":{"enum":["list","status","preview"]}}},"then":{"required":["path"]},"type":"object"},
  "name":"rewind"
}"#
        }
        Tool::RewindRestore => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Restore a checkpoint only if the current file matches a recorded post-write identity and digest. For historical restore supply current_checkpoint from preview. Requires explicit confirmation.",
  "inputSchema":{"additionalProperties":false,"properties":{"checkpoint":{"type":"string"},"confirm":{"const":true,"type":"boolean"},"current_checkpoint":{"type":"string"},"path":{"type":"string"}},"required":["path","checkpoint","confirm"],"type":"object"},
  "name":"rewind_restore"
}"#
        }
        Tool::RewindClear => {
            r#"{
  "annotations":{"destructiveHint":true,"readOnlyHint":false},
  "description":"Clear one owned checkpoint, or use archive=true to free an active slot while keeping the checkpoint available to preview and restore. Requires explicit confirmation.",
  "inputSchema":{"additionalProperties":false,"properties":{"archive":{"type":"boolean","default":false},"checkpoint":{"type":"string"},"confirm":{"const":true,"type":"boolean"},"path":{"type":"string"}},"required":["path","checkpoint","confirm"],"type":"object"},
  "name":"rewind_clear"
}"#
        }
        Tool::GoalCreate => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Create a persistent goal. Reuse request_id to safely retry the same creation.",
  "inputSchema":{"additionalProperties":false,"properties":{"acceptance_criteria":{"items":{"additionalProperties":false,"properties":{"description":{"type":"string"},"evidence":{"type":"string"}},"required":["description"],"type":"object"},"maxItems":32,"minItems":1,"type":"array"},"description":{"type":"string"},"request_id":{"type":"string"},"require_review":{"default":false,"description":"Require a separately prepared independent check and local operator signoff before completion","type":"boolean"},"roadmap":{"items":{"additionalProperties":false,"properties":{"completed":{"type":"boolean"},"description":{"type":"string"},"id":{"type":"string"},"subtasks":{"items":{"additionalProperties":false,"properties":{"completed":{"type":"boolean"},"description":{"type":"string"},"id":{"type":"string"},"subtasks":{"items":{"additionalProperties":false,"properties":{"completed":{"type":"boolean"},"description":{"type":"string"},"id":{"type":"string"}},"required":["id","description"],"type":"object"},"type":"array"}},"required":["id","description"],"type":"object"},"type":"array"}},"required":["id","description"],"type":"object"},"type":"array"}},"required":["description","request_id","acceptance_criteria"],"type":"object"},
  "name":"goal_create"
}"#
        }
        Tool::GoalGet => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Read the current goal, revision, roadmap, evidence and checkpoints.",
  "inputSchema":{"additionalProperties":false,"properties":{"goal_id":{"pattern":"^[0-9a-f]{32}$","type":"string"}},"required":["goal_id"],"type":"object"},
  "name":"goal_get"
}"#
        }
        Tool::GoalList => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"List the client's durable goals.",
  "inputSchema":{"additionalProperties":false,"properties":{"cursor":{"pattern":"^[0-9a-f]{32}$","type":"string"}},"required":[],"type":"object"},
  "name":"goal_list"
}"#
        }
        Tool::GoalUpdate => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Replace supplied progress fields using the current goal revision. Completing or removing the previous active item clears it unless an explicit incomplete active_task is supplied. Verify ownership before linking any durable jobs. Optionally save handoff atomically with progress and linked jobs.",
  "inputSchema":{"additionalProperties":false,"properties":{"acceptance_criteria":{"items":{"additionalProperties":false,"properties":{"description":{"type":"string"},"evidence":{"type":"string"}},"required":["description"],"type":"object"},"maxItems":32,"minItems":1,"type":"array"},"active_task":{"type":"string"},"blockers":{"items":{"type":"string"},"type":"array"},"decisions":{"items":{"type":"string"},"type":"array"},"evidence":{"items":{"type":"string"},"type":"array"},"findings":{"items":{"type":"string"},"type":"array"},"goal_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"jobs":{"items":{"type":"string"},"type":"array"},"progress":{"type":"string"},"revision":{"minimum":1,"type":"integer"},"roadmap":{"items":{"additionalProperties":false,"properties":{"completed":{"type":"boolean"},"description":{"type":"string"},"id":{"type":"string"},"subtasks":{"items":{"additionalProperties":false,"properties":{"completed":{"type":"boolean"},"description":{"type":"string"},"id":{"type":"string"},"subtasks":{"items":{"additionalProperties":false,"properties":{"completed":{"type":"boolean"},"description":{"type":"string"},"id":{"type":"string"}},"required":["id","description"],"type":"object"},"type":"array"}},"required":["id","description"],"type":"object"},"type":"array"}},"required":["id","description"],"type":"object"},"type":"array"},"state":{"enum":["running","blocked","failed"]},"handoff":{"additionalProperties":false,"properties":{"commits":{"default":[],"items":{"type":"string"},"type":["array","null"]},"completed_work":{"type":"string"},"files":{"default":[],"items":{"type":"string"},"type":["array","null"]},"jobs":{"default":[],"items":{"type":"string"},"type":["array","null"]},"next_action":{"type":"string"},"outstanding_work":{"type":"string"},"test_results":{"type":"string"}},"required":["completed_work","outstanding_work","test_results","next_action"],"type":"object"}},"required":["goal_id","revision"],"type":"object"},
  "name":"goal_update"
}"#
        }
        Tool::GoalCheckpoint => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Save a compact durable handoff for a later AI session. Omit commits, files and jobs if empty.",
  "inputSchema":{"additionalProperties":false,"properties":{"goal_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"handoff":{"additionalProperties":false,"properties":{"commits":{"default":[],"items":{"type":"string"},"type":["array","null"]},"completed_work":{"type":"string"},"files":{"default":[],"items":{"type":"string"},"type":["array","null"]},"jobs":{"default":[],"items":{"type":"string"},"type":["array","null"]},"next_action":{"type":"string"},"outstanding_work":{"type":"string"},"test_results":{"type":"string"}},"required":["completed_work","outstanding_work","test_results","next_action"],"type":"object"},"revision":{"minimum":1,"type":"integer"}},"required":["goal_id","revision","handoff"],"type":"object"},
  "name":"goal_checkpoint"
}"#
        }
        Tool::GoalNext => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":true},
  "description":"Read the next task, current revision, authenticated linked evidence and client continuation status. The connected AI supplies reasoning; continue with existing authorized tools and checkpoint before stopping.",
  "inputSchema":{"additionalProperties":false,"properties":{"goal_id":{"pattern":"^[0-9a-f]{32}$","type":"string"}},"required":["goal_id"],"type":"object"},
  "name":"goal_next"
}"#
        }
        Tool::GoalPause => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Pause this goal.",
  "inputSchema":{"additionalProperties":false,"properties":{"goal_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"revision":{"minimum":1,"type":"integer"}},"required":["goal_id","revision"],"type":"object"},
  "name":"goal_pause"
}"#
        }
        Tool::GoalResume => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Resume this goal after resolving its blockers.",
  "inputSchema":{"additionalProperties":false,"properties":{"goal_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"revision":{"minimum":1,"type":"integer"}},"required":["goal_id","revision"],"type":"object"},
  "name":"goal_resume"
}"#
        }
        Tool::GoalComplete => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Complete this goal after recording evidence for all criteria and completing its roadmap.",
  "inputSchema":{"additionalProperties":false,"properties":{"goal_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"revision":{"minimum":1,"type":"integer"}},"required":["goal_id","revision"],"type":"object"},
  "name":"goal_complete"
}"#
        }
        Tool::GoalCancel => {
            r#"{
  "annotations":{"destructiveHint":false,"readOnlyHint":false},
  "description":"Cancel this goal.",
  "inputSchema":{"additionalProperties":false,"properties":{"goal_id":{"pattern":"^[0-9a-f]{32}$","type":"string"},"revision":{"minimum":1,"type":"integer"}},"required":["goal_id","revision"],"type":"object"},
  "name":"goal_cancel"
}"#
        }
    }
}
