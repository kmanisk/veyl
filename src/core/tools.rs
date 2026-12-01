//! Portable native tool catalog: names, wire schemas, capability/action mapping.

use serde_json::{Value, json};

use super::capability::Action;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Tool {
    ReadFile,
    CosRead,
    CosFind,
    ViewImage,
    ProjectCheckpoint,
    BatchRead,
    WorkerInbox,
    ReviewRun,
    SearchFiles,
    GitInspect,
    SystemInfo,
    SystemInspect,
    ProjectContext,
    SystemContext,
    LoadPathRules,
    Remember,
    ChezmoiInspect,
    ProjectSkillsList,
    ProjectSkillLoad,
    ServiceStatus,
    WriteFile,
    ApplyPatch,
    CosApplyPatch,
    RunCommand,
    StartJob,
    JobStart,
    JobStatus,
    JobLogs,
    CancelJob,
    JobCancel,
    ListJobs,
    SkillsList,
    SkillsRead,
    SkillsValidate,
    ExtensionsList,
    ExtensionsInfo,
    ExtensionsSearch,
    ExtensionsProposeAdd,
    ExtensionsProposeRemove,
    McpList,
    McpInfo,
    McpStatus,
    McpTest,
    McpProposeAdd,
    McpProposeUpdate,
    McpProposeRemove,
    McpProposeDisable,
    SkillsProposeAdd,
    SkillsProposeRemove,
    UpstreamsList,
    UpstreamsCall,
    ListDirectory,
    DirectoryTree,
    FileInfo,
    EditFile,
    CreateDirectory,
    ExecCommand,
    CosExecCommand,
    CosWriteStdin,
    CosUpdatePlan,
    CosSessionFinish,
    CosUsage,
    CosAgents,
    CosCodeMode,
    CosAskUser,
    CosUserRequestStatus,
    CosSaveImage,
    JobWait,
    TaskRun,
    ProcessStart,
    ProcessInput,
    ProcessResize,
    ShellStatus,
    ShellReset,
    GitStatus,
    GitDiff,
    GitLog,
    GitAdd,
    GitCommit,
    GitBranch,
    GitCheckout,
    GitRestore,
    GitStash,
    GitReset,
    GitPull,
    GitPush,
    Rewind,
    RewindRestore,
    RewindClear,
    GoalCreate,
    GoalGet,
    GoalList,
    GoalUpdate,
    GoalCheckpoint,
    GoalNext,
    GoalPause,
    GoalResume,
    GoalComplete,
    GoalCancel,
}

impl Tool {
    pub const ALL: [Self; 99] = [
        Self::ReadFile,
        Self::CosRead,
        Self::CosFind,
        Self::ViewImage,
        Self::ProjectCheckpoint,
        Self::BatchRead,
        Self::WorkerInbox,
        Self::ReviewRun,
        Self::SearchFiles,
        Self::GitInspect,
        Self::SystemInfo,
        Self::SystemInspect,
        Self::ProjectContext,
        Self::SystemContext,
        Self::LoadPathRules,
        Self::Remember,
        Self::ChezmoiInspect,
        Self::ProjectSkillsList,
        Self::ProjectSkillLoad,
        Self::ServiceStatus,
        Self::WriteFile,
        Self::ApplyPatch,
        Self::CosApplyPatch,
        Self::RunCommand,
        Self::StartJob,
        Self::JobStart,
        Self::JobStatus,
        Self::JobLogs,
        Self::CancelJob,
        Self::JobCancel,
        Self::ListJobs,
        Self::SkillsList,
        Self::SkillsRead,
        Self::SkillsValidate,
        Self::ExtensionsList,
        Self::ExtensionsInfo,
        Self::ExtensionsSearch,
        Self::ExtensionsProposeAdd,
        Self::ExtensionsProposeRemove,
        Self::McpList,
        Self::McpInfo,
        Self::McpStatus,
        Self::McpTest,
        Self::McpProposeAdd,
        Self::McpProposeUpdate,
        Self::McpProposeRemove,
        Self::McpProposeDisable,
        Self::SkillsProposeAdd,
        Self::SkillsProposeRemove,
        Self::UpstreamsList,
        Self::UpstreamsCall,
        Self::ListDirectory,
        Self::DirectoryTree,
        Self::FileInfo,
        Self::EditFile,
        Self::CreateDirectory,
        Self::ExecCommand,
        Self::CosExecCommand,
        Self::CosWriteStdin,
        Self::CosUpdatePlan,
        Self::CosSessionFinish,
        Self::CosUsage,
        Self::CosAgents,
        Self::CosCodeMode,
        Self::CosAskUser,
        Self::CosUserRequestStatus,
        Self::CosSaveImage,
        Self::JobWait,
        Self::TaskRun,
        Self::ProcessStart,
        Self::ProcessInput,
        Self::ProcessResize,
        Self::ShellStatus,
        Self::ShellReset,
        Self::GitStatus,
        Self::GitDiff,
        Self::GitLog,
        Self::GitAdd,
        Self::GitCommit,
        Self::GitBranch,
        Self::GitCheckout,
        Self::GitRestore,
        Self::GitStash,
        Self::GitReset,
        Self::GitPull,
        Self::GitPush,
        Self::Rewind,
        Self::RewindRestore,
        Self::RewindClear,
        Self::GoalCreate,
        Self::GoalGet,
        Self::GoalList,
        Self::GoalUpdate,
        Self::GoalCheckpoint,
        Self::GoalNext,
        Self::GoalPause,
        Self::GoalResume,
        Self::GoalComplete,
        Self::GoalCancel,
    ];

    pub fn parse(name: &str) -> Option<Self> {
        if name == "write_stdin" { return Some(Self::CosWriteStdin); }
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ReadFile => "read_file",
            Self::CosRead => "read",
            Self::CosFind => "find",
            Self::ViewImage => "view_image",
            Self::ProjectCheckpoint => "project_checkpoint",
            Self::BatchRead => "batch_read",
            Self::WorkerInbox => "worker_inbox",
            Self::ReviewRun => "review_run",
            Self::SearchFiles => "search_files",
            Self::GitInspect => "git_inspect",
            Self::SystemInfo => "system_info",
            Self::SystemInspect => "system_inspect",
            Self::ProjectContext => "project_context",
            Self::SystemContext => "system_context",
            Self::LoadPathRules => "load_path_rules",
            Self::Remember => "remember",
            Self::ChezmoiInspect => "chezmoi_inspect",
            Self::ProjectSkillsList => "list_skills",
            Self::ProjectSkillLoad => "load_skill",
            Self::ServiceStatus => "service_status",
            Self::WriteFile => "write_file",
            Self::ApplyPatch => "apply_patch",
            Self::CosApplyPatch => "cos_apply_patch",
            Self::RunCommand => "run_command",
            Self::StartJob => "start_job",
            Self::JobStart => "job_start",
            Self::JobStatus => "job_status",
            Self::JobLogs => "job_logs",
            Self::CancelJob => "cancel_job",
            Self::JobCancel => "job_cancel",
            Self::ListJobs => "list_jobs",
            Self::SkillsList => "skills_list",
            Self::SkillsRead => "skills_read",
            Self::SkillsValidate => "skills_validate",
            Self::ExtensionsList => "extensions_list",
            Self::ExtensionsInfo => "extensions_info",
            Self::ExtensionsSearch => "extensions_search",
            Self::ExtensionsProposeAdd => "extensions_propose_add",
            Self::ExtensionsProposeRemove => "extensions_propose_remove",
            Self::McpList => "mcp_list",
            Self::McpInfo => "mcp_info",
            Self::McpStatus => "mcp_status",
            Self::McpTest => "mcp_test",
            Self::McpProposeAdd => "mcp_propose_add",
            Self::McpProposeUpdate => "mcp_propose_update",
            Self::McpProposeRemove => "mcp_propose_remove",
            Self::McpProposeDisable => "mcp_propose_disable",
            Self::SkillsProposeAdd => "skills_propose_add",
            Self::SkillsProposeRemove => "skills_propose_remove",
            Self::UpstreamsList => "mcp_servers_list",
            Self::UpstreamsCall => "mcp_servers_call",
            Self::ListDirectory => "list_directory",
            Self::DirectoryTree => "directory_tree",
            Self::FileInfo => "file_info",
            Self::EditFile => "edit_file",
            Self::CreateDirectory => "create_directory",
            Self::ExecCommand => "exec_command",
            Self::CosExecCommand => "cos_exec_command",
            Self::CosWriteStdin => "cos_write_stdin",
            Self::CosUpdatePlan => "update_plan",
            Self::CosSessionFinish => "session_finish",
            Self::CosUsage => "usage",
            Self::CosAgents => "agents",
            Self::CosCodeMode => "exec",
            Self::CosAskUser => "ask_user_to_run",
            Self::CosUserRequestStatus => "user_request_status",
            Self::CosSaveImage => "save_image",
            Self::JobWait => "job_wait",
            Self::TaskRun => "task_run",
            Self::ProcessStart => "process_start",
            Self::ProcessInput => "process_input",
            Self::ProcessResize => "process_resize",
            Self::ShellStatus => "shell_status",
            Self::ShellReset => "shell_reset",
            Self::GitStatus => "git_status",
            Self::GitDiff => "git_diff",
            Self::GitLog => "git_log",
            Self::GitAdd => "git_add",
            Self::GitCommit => "git_commit",
            Self::GitBranch => "git_branch",
            Self::GitCheckout => "git_checkout",
            Self::GitRestore => "git_restore",
            Self::GitStash => "git_stash",
            Self::GitReset => "git_reset",
            Self::GitPull => "git_pull",
            Self::GitPush => "git_push",
            Self::Rewind => "rewind",
            Self::RewindRestore => "rewind_restore",
            Self::RewindClear => "rewind_clear",
            Self::GoalCreate => "goal_create",
            Self::GoalGet => "goal_get",
            Self::GoalList => "goal_list",
            Self::GoalUpdate => "goal_update",
            Self::GoalCheckpoint => "goal_checkpoint",
            Self::GoalNext => "goal_next",
            Self::GoalPause => "goal_pause",
            Self::GoalResume => "goal_resume",
            Self::GoalComplete => "goal_complete",
            Self::GoalCancel => "goal_cancel",
        }
    }

    pub fn action(self) -> Action {
        match self {
            Self::ReadFile => Action::ReadFile,
            Self::CosRead => Action::ReadFile,
            Self::CosFind => Action::SearchFiles,
            Self::ViewImage => Action::ViewImage,
            Self::ProjectCheckpoint => Action::ProjectCheckpoint,
            Self::BatchRead => Action::BatchRead,
            Self::WorkerInbox => Action::WorkerInbox,
            Self::ReviewRun => Action::ReviewRun,
            Self::SearchFiles => Action::SearchFiles,
            Self::GitInspect => Action::GitInspect,
            Self::SystemInfo => Action::SystemInfo,
            Self::SystemInspect => Action::SystemInspect,
            Self::ProjectContext => Action::ProjectContext,
            Self::SystemContext => Action::SystemContext,
            Self::LoadPathRules => Action::LoadPathRules,
            Self::Remember => Action::Remember,
            Self::ChezmoiInspect => Action::ChezmoiInspect,
            Self::ProjectSkillsList => Action::ListProjectSkills,
            Self::ProjectSkillLoad => Action::LoadProjectSkill,
            Self::ServiceStatus => Action::ServiceStatus,
            Self::WriteFile | Self::CosSaveImage => Action::WriteFile,
            Self::ApplyPatch => Action::ApplyPatch,
            Self::CosApplyPatch => Action::ApplyPatch,
            Self::RunCommand => Action::RunShortJob,
            Self::StartJob | Self::JobStart => Action::StartJob,
            Self::JobStatus => Action::JobStatus,
            Self::JobLogs => Action::JobLogs,
            Self::CancelJob | Self::JobCancel => Action::CancelJob,
            Self::ListJobs => Action::ListJobs,
            Self::SkillsList => Action::ListSkills,
            Self::SkillsRead => Action::ReadSkill,
            Self::SkillsValidate => Action::SkillsValidate,
            Self::ExtensionsList | Self::ExtensionsInfo | Self::ExtensionsSearch => {
                Action::ExtensionsInspect
            }
            Self::McpList | Self::McpStatus | Self::McpInfo => Action::McpInspect,
            Self::McpTest => Action::McpTest,
            Self::ExtensionsProposeAdd
            | Self::ExtensionsProposeRemove
            | Self::McpProposeAdd
            | Self::McpProposeUpdate
            | Self::McpProposeRemove
            | Self::McpProposeDisable
            | Self::SkillsProposeAdd
            | Self::SkillsProposeRemove => Action::ProposeExtension,
            Self::UpstreamsList => Action::ListUpstreams,
            Self::UpstreamsCall => Action::CallUpstream,
            Self::ListDirectory | Self::DirectoryTree => Action::SearchFiles,
            Self::FileInfo => Action::ReadFile,
            Self::EditFile => Action::ApplyPatch,
            Self::CreateDirectory => Action::WriteFile,
            Self::ExecCommand | Self::CosExecCommand => Action::RunShortJob,
            Self::CosWriteStdin => Action::ProcessInput,
            Self::CosUpdatePlan | Self::CosSessionFinish | Self::CosUsage | Self::CosAgents | Self::CosCodeMode | Self::CosAskUser | Self::CosUserRequestStatus => Action::ProjectCheckpoint,
            Self::JobWait => Action::JobStatus,
            Self::TaskRun => Action::StartJob,
            Self::ProcessStart => Action::ProcessStart,
            Self::ProcessInput => Action::ProcessInput,
            Self::ProcessResize => Action::ProcessResize,
            Self::ShellStatus => Action::ShellStatus,
            Self::ShellReset => Action::ShellReset,
            Self::GitStatus => Action::GitStatus,
            Self::GitDiff => Action::GitDiff,
            Self::GitLog => Action::GitLog,
            Self::GitAdd => Action::GitAdd,
            Self::GitCommit => Action::GitCommit,
            Self::GitBranch => Action::GitBranch,
            Self::GitCheckout => Action::GitCheckout,
            Self::GitRestore => Action::GitRestore,
            Self::GitStash => Action::GitStash,
            Self::GitReset => Action::GitReset,
            Self::GitPull => Action::GitPull,
            Self::GitPush => Action::GitPush,
            Self::Rewind => Action::Rewind,
            Self::RewindRestore => Action::RewindRestore,
            Self::RewindClear => Action::RewindClear,
            Self::GoalGet | Self::GoalList | Self::GoalNext => Action::GoalRead,
            Self::GoalCreate
            | Self::GoalUpdate
            | Self::GoalCheckpoint
            | Self::GoalPause
            | Self::GoalResume
            | Self::GoalComplete
            | Self::GoalCancel => Action::GoalWrite,
        }
    }

    pub fn is_git(self) -> bool {
        matches!(
            self,
            Self::GitStatus
                | Self::GitDiff
                | Self::GitLog
                | Self::GitAdd
                | Self::GitCommit
                | Self::GitBranch
                | Self::GitCheckout
                | Self::GitRestore
                | Self::GitStash
                | Self::GitReset
                | Self::GitPull
                | Self::GitPush
        )
    }

    pub fn is_extension(self) -> bool {
        matches!(
            self,
            Self::SkillsValidate
                | Self::ExtensionsList
                | Self::ExtensionsInfo
                | Self::ExtensionsSearch
                | Self::ExtensionsProposeAdd
                | Self::ExtensionsProposeRemove
                | Self::McpList
                | Self::McpInfo
                | Self::McpStatus
                | Self::McpTest
                | Self::McpProposeAdd
                | Self::McpProposeUpdate
                | Self::McpProposeRemove
                | Self::McpProposeDisable
                | Self::SkillsProposeAdd
                | Self::SkillsProposeRemove
        )
    }

    pub fn inspection(self) -> bool {
        matches!(
            self,
            Self::SearchFiles
                | Self::GitInspect
                | Self::SystemInfo
                | Self::SystemInspect
                | Self::ProjectContext
                | Self::SystemContext
                | Self::LoadPathRules
                | Self::ChezmoiInspect
                | Self::ProjectSkillsList
                | Self::ProjectSkillLoad
                | Self::ServiceStatus
                | Self::ListDirectory
                | Self::DirectoryTree
                | Self::FileInfo
        )
    }

    pub fn process_control(self) -> bool {
        matches!(
            self,
            Self::ProcessStart
                | Self::ProcessInput
                | Self::ProcessResize
                | Self::ShellStatus
                | Self::ShellReset
        )
    }

    pub fn is_rewind(self) -> bool {
        matches!(self, Self::Rewind | Self::RewindRestore | Self::RewindClear)
    }

    pub fn is_goal(self) -> bool {
        matches!(self.action(), Action::GoalRead | Action::GoalWrite)
    }

    /// These tools require an explicitly granted, signed provider session.
    pub fn is_cos_session(self) -> bool {
        matches!(self, Self::CosUpdatePlan | Self::CosSessionFinish | Self::CosUsage | Self::CosAgents | Self::CosAskUser | Self::CosUserRequestStatus)
    }

    pub fn in_yolo_preset(self, jobs: bool, skills: bool) -> bool {
        if self.is_rewind() || self.is_cos_session() || matches!(self, Self::CosCodeMode | Self::CosSaveImage) || matches!(self, Self::CosRead | Self::CosFind | Self::CosApplyPatch | Self::CosExecCommand | Self::CosWriteStdin) {
            return false;
        }
        match self.action() {
            Action::ReadFile
            | Action::SearchFiles
            | Action::GitInspect
            | Action::GitStatus
            | Action::GitDiff
            | Action::GitLog
            | Action::SystemInfo
            | Action::SystemInspect
            | Action::ProjectContext
            | Action::SystemContext
            | Action::LoadPathRules
            | Action::Remember
            | Action::ChezmoiInspect
            | Action::ListProjectSkills
            | Action::LoadProjectSkill
            | Action::ServiceStatus
            | Action::WriteFile
            | Action::ApplyPatch => true,
            Action::ListSkills | Action::ReadSkill => skills,
            Action::GitAdd
            | Action::GitCommit
            | Action::GitBranch
            | Action::GitCheckout
            | Action::GitRestore
            | Action::GitStash
            | Action::GitReset
            | Action::GitPull
            | Action::GitPush
            | Action::SkillsValidate
            | Action::ExtensionsInspect
            | Action::McpInspect
            | Action::McpTest
            | Action::ProposeExtension
            | Action::ListUpstreams
            | Action::CallUpstream => true,
            Action::GoalRead | Action::GoalWrite => true,
            action if action.is_job() => jobs,
            _ => false,
        }
    }

    pub fn schema(self) -> Value {
        match self {
            Self::CosAskUser => json!({
                "name":self.name(),"description":"Record an inert human request. Only the local operator may decide it; never executes a command.",
                "inputSchema":{"type":"object","additionalProperties":false,"required":["command","purpose"],"properties":{
                    "command":{"type":"string","minLength":1,"maxLength":8192},"purpose":{"type":"string","minLength":1,"maxLength":300},
                    "workdir":{"type":"string","maxLength":500},"constraints":{"type":"string","maxLength":300},
                    "expected":{"type":"array","maxItems":10,"items":{"type":"string","maxLength":500}},
                    "timeout_seconds":{"type":"integer","minimum":1,"maximum":86400,"default":3600}}},
                "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
            }),
            Self::CosUserRequestStatus => json!({
                "name":self.name(),"description":"Inspect an owned request and expected-file existence, size and mtime only; never reads contents.",
                "inputSchema":{"type":"object","additionalProperties":false,"required":["id"],"properties":{"id":{"type":"string","pattern":"^ur_[0-9a-f]{12}$"}}},
                "annotations":{"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}
            }),
            Self::CosSaveImage => json!({
                "name":"save_image","description":"Export validated static 8-bit RGB/RGBA PNG bytes. JPEG/WebP/animation unsupported. Exactly one of base64 data or source_path, 512 KiB maximum. Existing parent and explicit matching extension; overwrite defaults false. Signed provider session, no retrieval or network.",
                "inputSchema":{"type":"object","additionalProperties":false,"required":["path"],"properties":{
                    "path":{"type":"string","maxLength":1024},"data":{"type":"string","maxLength":699052},
                    "source_path":{"type":"string","maxLength":1024},"overwrite":{"type":"boolean","default":false}},
                    "oneOf":[{"required":["data"]},{"required":["source_path"]}]},
                "annotations":{"readOnlyHint":false,"destructiveHint":true,"idempotentHint":false,"openWorldHint":false}
            }),
            Self::CosCodeMode => json!({
                "name":"exec","description":"Execute a finite native structured program, not JavaScript. Only independently granted read_file/write_file, literal paths, previous zero-based step text references and optional equality condition. No processes, nesting, terminal tools or network. Signed provider turn required.",
                "inputSchema":{"type":"object","additionalProperties":false,"required":["steps"],"properties":{
                    "timeout_ms":{"type":"integer","minimum":1,"maximum":20000,"default":20000},
                    "steps":{"type":"array","minItems":1,"maxItems":32,"items":{"type":"object","additionalProperties":false,"required":["tool","arguments"],"properties":{
                        "tool":{"enum":["read_file","write_file"]},
                        "arguments":{"type":"object","additionalProperties":false,"required":["path"],"properties":{
                            "path":{"type":"string","maxLength":1024},"content":{"oneOf":[{"type":"string"},{"type":"object","required":["step"],"additionalProperties":false,"properties":{"step":{"type":"integer","minimum":0,"maximum":31}}}]},"overwrite":{"type":"boolean"}}},
                        "when":{"type":"object","additionalProperties":false,"required":["step","equals"],"properties":{"step":{"type":"integer","minimum":0,"maximum":31},"equals":{"type":"string"}}}
                    }}}}},
                "annotations":{"readOnlyHint":false,"destructiveHint":true,"idempotentHint":false,"openWorldHint":false}
            }),
            Self::CosUpdatePlan => json!({
                "name":self.name(),"description":"Replace the complete plan of the authenticated provider session. At most one step may be in progress.",
                "inputSchema":{"type":"object","additionalProperties":false,"required":["plan"],"properties":{
                    "explanation":{"type":"string","maxLength":1000},
                    "plan":{"type":"array","maxItems":12,"items":{"type":"object","additionalProperties":false,"required":["step","status"],"properties":{
                        "step":{"type":"string","minLength":1,"maxLength":160},
                        "status":{"enum":["pending","in_progress","completed"]},
                        "details":{"type":"string","maxLength":2000}}}}}},
                "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
            }),
            Self::CosSessionFinish => json!({
                "name":self.name(),"description":"Finish the authenticated provider session and stop its ephemeral commands. Further mutations are denied.",
                "inputSchema":{"type":"object","additionalProperties":false,"required":["summary"],"properties":{"summary":{"type":"string","minLength":1,"maxLength":1000}}},
                "annotations":{"readOnlyHint":false,"destructiveHint":false,"openWorldHint":false}
            }),
            Self::CosUsage => json!({
                "name":self.name(),"description":"Report locally observed signed tool-call counts and JSON bytes, not provider tokens or quota.",
                "inputSchema":{"type":"object","additionalProperties":false,"properties":{}},
                "annotations":{"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}
            }),
            Self::CosAgents => json!({
                "name":self.name(),"description":"Read status of provider sessions within the current authenticated client authorization. No spawn, delegation or messaging.",
                "inputSchema":{"type":"object","additionalProperties":false,"required":["action"],"properties":{"action":{"const":"status"}}},
                "annotations":{"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}
            }),
            Self::CosExecCommand | Self::CosWriteStdin => {
                let input = if self == Self::CosExecCommand {
                    json!({"type":"object","properties":{
                        "cmd":{"type":"string"},"cmds":{"type":"array","minItems":1,"maxItems":20,"items":{"type":"string"}},
                        "workdir":{"type":"string"},"tty":{"type":"boolean"},"yield_time_ms":{"type":"integer","minimum":0,"maximum":4294967295_u64},
                        "max_output_tokens":{"type":"integer","minimum":0,"maximum":4294967295_u64},
                        "shell":{"type":"string"},"login":{"type":"boolean"}},
                        "oneOf":[{"required":["cmd"]},{"required":["cmds"]}],"additionalProperties":false})
                } else {
                    json!({"type":"object","properties":{"session_id":{"type":"integer","minimum":-2147483648_i64,"maximum":2147483647},
                        "chars":{"type":"string"},"yield_time_ms":{"type":"integer","minimum":0,"maximum":4294967295_u64},
                        "max_output_tokens":{"type":"integer","minimum":0,"maximum":4294967295_u64}},
                        "required":["session_id"],"additionalProperties":false})
                };
                json!({"name":self.name(),"description":if self == Self::CosExecCommand {
                    "Run a separately granted, ephemeral command in a confined Linux workspace. Running output yields an owner-bound session ID; use write_stdin to poll or send PTY input."
                } else {"Poll an owned ephemeral command session, send PTY input, or cancel it with Ctrl-C."},
                    "inputSchema":input,"outputSchema":{"type":"object","properties":{
                        "chunk_id":{"type":"string"},"wall_time_seconds":{"type":"number"},
                        "exit_code":{"type":"integer"},"session_id":{"type":"integer"},"output":{"type":"string"},
                        "stdout":{"type":"string"},"stderr":{"type":"string"},
                        "stdout_truncated":{"type":"boolean"},"stderr_truncated":{"type":"boolean"},
                        "output_truncated":{"type":"boolean"},"output_omitted_bytes":{"type":"integer"},
                        "signal":{"type":["integer","null"]},"termination_reason":{"type":"string"},
                        "git_integrity":{"type":"string"},"supplemental_context":{"type":"string"}},
                        "required":["wall_time_seconds","output"],"additionalProperties":false},
                    "annotations":{"readOnlyHint":false,"destructiveHint":true}})
            }
            Self::CosRead => json!({
                "name":self.name(),"title":"Read files and folders",
                "description":"Read numbered text ranges, directory entries, metadata or validated images from explicitly granted workspace paths. Supports bounded * ? ** globs.",
                "inputSchema":{"type":"object","properties":{
                    "paths":{"type":"array","minItems":1,"maxItems":20,"items":{"type":"string","minLength":1,"maxLength":4096}},
                    "start_line":{"type":"integer","minimum":1,"maximum":100000000},
                    "end_line":{"type":"integer","minimum":1,"maximum":100000000},
                    "max_bytes":{"type":"integer","minimum":1,"maximum":524288}},
                    "required":["paths"],"additionalProperties":false},
                "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
            }),
            Self::CosFind => json!({
                "name":self.name(),"title":"Find files or text",
                "description":"Find names or matching text in an approved workspace without running caller commands. Bounded search with include/exclude filters.",
                "inputSchema":{"type":"object","properties":{
                    "query":{"type":"string","maxLength":1000},
                    "path":{"type":"string","minLength":1,"maxLength":4096},
                    "mode":{"type":"string","enum":["name","content"]},
                    "include":{"type":"string","maxLength":200},
                    "exclude":{"type":"array","maxItems":50,"items":{"type":"string","minLength":1,"maxLength":100}},
                    "case_sensitive":{"type":"boolean"},"regex":{"type":"boolean"},
                    "max_results":{"type":"integer","minimum":1,"maximum":500}},
                    "required":["query"],"additionalProperties":false},
                "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
            }),
            Self::ReviewRun => json!({
                "name":self.name(),"description":"Run or reconcile an exact prepared independent review against a read-only pinned Git snapshot. No caller-supplied command.",
                "inputSchema":{"type":"object","properties":{"goal_id":{"type":"string"},"request_id":{"type":"string","minLength":64,"maxLength":64}},"required":["goal_id","request_id"],"additionalProperties":false},
                "annotations":{"readOnlyHint":false,"destructiveHint":false}
            }),
            Self::WorkerInbox => json!({
                "name":self.name(),"description":"Poll, dispatch an operator-approved fixed profile, or acknowledge an exact locally offered worker task. Does not inherit owner authority.",
                "inputSchema":{"type":"object","properties":{
                    "action":{"enum":["poll","dispatch","ack"]},"goal_id":{"type":"string"},"sequence":{"type":"integer","minimum":1},
                    "claim":{"type":"string","minLength":32,"maxLength":32},"result":{"type":"string","maxLength":1024}},
                    "required":["action","goal_id","sequence"],"additionalProperties":false},
                "annotations":{"readOnlyHint":false,"destructiveHint":false}
            }),
            Self::BatchRead => json!({
                "name":self.name(),
                "description":"Run up to eight individually authorized native read-only calls in one request; no code, mutation, upstream or recursive calls. Stops on error or budget.",
                "inputSchema":{"type":"object","properties":{"calls":{"type":"array","minItems":1,"maxItems":8,
                    "items":{"type":"object","properties":{"name":{"type":"string"},"arguments":{"type":"object"}},
                    "required":["name","arguments"],"additionalProperties":false}}},"required":["calls"],"additionalProperties":false},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::GoalCreate
            | Self::GoalGet
            | Self::GoalList
            | Self::GoalUpdate
            | Self::GoalCheckpoint
            | Self::GoalNext
            | Self::GoalPause
            | Self::GoalResume
            | Self::GoalComplete
            | Self::GoalCancel => self.goal_schema(),
            Self::ViewImage => json!({
                "name":self.name(),
                "description":"Inspect an explicitly granted workspace image (PNG, JPEG, GIF, WebP). Decodes a bounded first frame and returns a normalized PNG image. No URL access.",
                "inputSchema":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::ProjectCheckpoint => json!({
                "name":self.name(),
                "description":"Capture bounded text paths (capture), raw bytes up to 64 MiB total (capture_binary), Git-tracked and nonignored files (capture_tree), or explicitly absent directory paths (capture_dirs). Preview and restore files or prune verified new empty directories bottom-up (prune_dirs), with a fresh guard and confirmation. recover_delete reverses interrupted file removal. preview_tree returns a batch revision and eligible new directories; restore_tree requires that revision as expect and confirmation, then restores files and quarantines verified empty directories bottom-up. batch_status reads durable per-path receipts. Recover retained directories top-down with recover_batch_delete before previewing file undo; clear explicitly discards empty retained directories. Mutations require rewind_restore and write_file; clear requires rewind_clear. Never recursively delete files or modify Git state.",
                "inputSchema":{"type":"object","properties":{"action":{"enum":["capture","capture_binary","capture_tree","capture_dirs","list","preview","restore","clear","recover_delete","prune_dirs","preview_tree","restore_tree","batch_status","recover_batch_delete"]},"paths":{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":16},"request_id":{"type":"string","maxLength":128},"checkpoint":{"type":"string"},"path":{"type":"string"},"expect":{"type":"string"},"confirm":{"type":"boolean","const":true}},"required":["action"],"additionalProperties":false},
                "annotations":{"readOnlyHint":false,"destructiveHint":true}
            }),
            Self::ReadFile => json!({
                "name": "read_file",
                "description": "Read a UTF-8 text file relative to the configured allowed root (max 65536 bytes)",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "Relative file path inside the configured root"
                        }
                    },
                    "required": ["path"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "destructiveHint": false }
            }),
            Self::Rewind => json!({
                "name":self.name(),
                "description":"List or preview owned TimeShift file snapshots. Explicit grant enables automatic checkpoints before native file writes and patches.",
                "inputSchema":{"type":"object","properties":{"path":{"type":"string"},"action":{"enum":["list","status","preview"]},"checkpoint":{"type":"string"}},"required":["path","action"],"additionalProperties":false},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::RewindRestore | Self::RewindClear => json!({
                "name":self.name(),
                "description":if self == Self::RewindRestore {"Restore a checkpoint only if the current file matches a recorded post-write identity and digest. For historical restore supply current_checkpoint from preview. Requires explicit confirmation."} else {"Clear one owned checkpoint. Requires explicit confirmation."},
                "inputSchema":{"type":"object","properties":if self == Self::RewindRestore {json!({"path":{"type":"string"},"checkpoint":{"type":"string"},"current_checkpoint":{"type":"string"},"confirm":{"type":"boolean","const":true}})} else {json!({"path":{"type":"string"},"checkpoint":{"type":"string"},"confirm":{"type":"boolean","const":true}})},"required":["path","checkpoint","confirm"],"additionalProperties":false},
                "annotations":{"readOnlyHint":false,"destructiveHint":true}
            }),
            Self::WriteFile => json!({
                "name": "write_file",
                "description": "Atomically write up to 65536 bytes of UTF-8 within the allowed root",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "content": {"type": "string"},
                        "overwrite": {"type": "boolean", "default": false}
                    },
                    "required": ["path", "content"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::ApplyPatch => json!({
                "name": "apply_patch",
                "description": "Replace one exact text occurrence in a UTF-8 file guarded by its SHA-256",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "expected_sha256": {"type": "string", "pattern": "^[a-fA-F0-9]{64}$"},
                        "old": {"type": "string", "minLength": 1},
                        "new": {"type": "string"}
                    },
                    "required": ["path", "expected_sha256", "old", "new"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::CosApplyPatch => json!({
                "name": "cos_apply_patch",
                "description": "Apply a bounded multi-file patch. All hunks are verified before atomic per-file publication. Requires explicit cos_apply_patch and per-operation grants.",
                "inputSchema":{"type":"object","properties":{"patch":{"type":"string"}},"required":["patch"],"additionalProperties":false},
                "annotations":{"readOnlyHint":false,"destructiveHint":true,"idempotentHint":false,"openWorldHint":false}
            }),
            Self::SkillsList => json!({
                "name": "skills_list",
                "description": "List authorized, enabled instruction packages",
                "inputSchema": {"type": "object", "additionalProperties": false},
                "annotations": {"readOnlyHint": true, "destructiveHint": false}
            }),
            Self::SkillsRead => json!({
                "name": "skills_read",
                "description": "Read an authorized instruction package without executing it",
                "inputSchema": {"type": "object", "properties": {"name": {"type": "string"}},
                    "required": ["name"], "additionalProperties": false},
                "annotations": {"readOnlyHint": true, "destructiveHint": false}
            }),
            Self::SkillsValidate => json!({
                "name": "skills_validate",
                "description": "Validate granted operator skills and workspace project skills without executing anything",
                "inputSchema": {"type": "object", "additionalProperties": false},
                "annotations": {"readOnlyHint": true, "destructiveHint": false}
            }),
            Self::ExtensionsList | Self::ExtensionsInfo => json!({
                "name": self.name(),
                "description": "Inspect granted extensions, skills, and upstream server metadata without executing providers",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": {"type": "string", "maxLength": 128},
                        "query": {"type": "string", "maxLength": 128},
                        "scope": {"type": "string", "enum": ["user", "project"]}
                    },
                    "additionalProperties": false
                },
                "annotations": {"readOnlyHint": true, "destructiveHint": false}
            }),
            Self::ExtensionsSearch => json!({
                "name": "extensions_search",
                "description": "Search the bundled, metadata-verified integration catalog offline without executing providers",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "maxLength": 128},
                        "category": {"type": "string", "maxLength": 80},
                        "type": {"type": "string", "enum": ["mcp", "skill", "tool"]},
                        "limit": {"type": "integer", "minimum": 1, "maximum": 50, "default": 20}
                    },
                    "additionalProperties": false
                },
                "annotations": {"readOnlyHint": true, "destructiveHint": false}
            }),
            Self::McpList | Self::McpStatus => json!({
                "name": self.name(),
                "description": "Passively list granted upstream MCP server configuration metadata without connecting",
                "inputSchema": {"type": "object", "additionalProperties": false},
                "annotations": {"readOnlyHint": true, "destructiveHint": false}
            }),
            Self::McpInfo => json!({
                "name": "mcp_info",
                "description": "Inspect redacted configuration summary and SHA-256 provider_fingerprint for a granted upstream server",
                "inputSchema": {
                    "type": "object",
                    "properties": {"name": {"type": "string", "maxLength": 128}},
                    "required": ["name"],
                    "additionalProperties": false
                },
                "annotations": {"readOnlyHint": true, "destructiveHint": false}
            }),
            Self::McpTest => json!({
                "name": "mcp_test",
                "description": "Probe a granted upstream MCP server cleanly, bound to provider_fingerprint from mcp_info",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": {"type": "string", "maxLength": 128},
                        "provider_fingerprint": {"type": "string", "pattern": "^[a-f0-9]{64}$"}
                    },
                    "required": ["name", "provider_fingerprint"],
                    "additionalProperties": false
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false}
            }),
            Self::ExtensionsProposeAdd
            | Self::ExtensionsProposeRemove
            | Self::McpProposeAdd
            | Self::McpProposeUpdate
            | Self::McpProposeRemove
            | Self::McpProposeDisable
            | Self::SkillsProposeAdd
            | Self::SkillsProposeRemove => {
                let is_add = matches!(
                    self,
                    Self::ExtensionsProposeAdd | Self::McpProposeAdd | Self::SkillsProposeAdd
                );
                let required = if is_add {
                    json!(["source"])
                } else {
                    json!(["name"])
                };
                json!({
                    "name": self.name(),
                    "description": "Create an inert operator-review request. Does not download, install, approve, sign, enable, or execute code.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "name": {"type": "string", "maxLength": 128},
                            "source": {"type": "string", "maxLength": 2048},
                            "selection": {"type": "array", "maxItems": 64, "items": {"type": "string", "maxLength": 128}},
                            "scope": {"type": "string", "enum": ["user", "project"], "default": "project"},
                            "provider_fingerprint": {"type": "string", "pattern": "^[a-f0-9]{64}$"}
                        },
                        "required": required,
                        "additionalProperties": false
                    },
                    "annotations": {"readOnlyHint": true, "destructiveHint": false}
                })
            }
            Self::UpstreamsList => json!({
                "name": "mcp_servers_list",
                "description": "List granted upstream MCP servers",
                "inputSchema": {"type":"object","additionalProperties":false}
            }),
            Self::UpstreamsCall => json!({
                "name": "mcp_servers_call",
                "description": "Invoke a discovered and granted namespaced upstream tool",
                "inputSchema": {"type":"object","properties":{"name":{"type":"string"},"arguments":{"type":"object"}},
                    "required":["name"],"additionalProperties":false}
            }),
            Self::SearchFiles => {
                json!({"name":"search_files","description":"Bounded literal path or UTF-8 content search in the configured workspace","inputSchema":{"type":"object","required":["query"],"additionalProperties":false,"properties":{"path":{"type":"string"},"query":{"type":"string"},"content":{"type":"boolean"}}}})
            }
            Self::GitInspect => {
                json!({"name":"git_inspect","description":"Inspect a Git checkout in a bounded read-only offline snapshot","inputSchema":{"type":"object","required":["operation"],"additionalProperties":false,"properties":{"path":{"type":"string"},"operation":{"enum":["info","status","diff","history"]}}}})
            }
            Self::SystemInfo => {
                json!({"name":"system_info","description":"Read Linux resource totals and workspace filesystem capacity","inputSchema":{"type":"object","additionalProperties":false}})
            }
            Self::SystemInspect => json!({
                "name":"system_inspect",
                "description":"Read structured Linux subsystem status with bounded fixed read-only probes, including processes, network rates, GPU telemetry (without waking suspended hardware), Sway outputs/workspaces, audio devices and failed systemd units.",
                "inputSchema":{"type":"object","additionalProperties":false,"properties":{"sections":{"type":"array","minItems":1,"maxItems":10,"uniqueItems":true,"items":{"enum":["resources","processes","gpu","storage","network","audio","bluetooth","desktop","sway","services"]}}}},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::ProjectContext => json!({
                "name":"project_context","description":"Read bounded AGENTS.md, CLAUDE.md, README.md and project handoff documents within the granted workspace. No agent configuration or credential scanning.",
                "inputSchema":{"type":"object","additionalProperties":false,"properties":{"path":{"type":"string"},"max_depth":{"type":"integer","minimum":0,"maximum":3},"max_bytes_per_file":{"type":"integer","minimum":1,"maximum":16000}}},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::SystemContext => json!({
                "name":"system_context","description":"Read explicitly named system documentation from a granted workspace containing the host configuration repository. No host context token or permission elevation.",
                "inputSchema":{"type":"object","additionalProperties":false,"properties":{"path":{"type":"string"},"docs":{"type":"array","minItems":1,"maxItems":4,"uniqueItems":true,"items":{"enum":["agents","current_state","philosophy","subsystem_map"]}},"max_bytes_per_file":{"type":"integer","minimum":1,"maximum":16000},"max_bytes_each":{"type":"integer","minimum":1,"maximum":16000}}},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::LoadPathRules => json!({
                "name":"load_path_rules","description":"Match .claude/rules/*.md YAML paths frontmatter globs against a target path inside the approved workspace",
                "inputSchema":{"type":"object","required":["path"],"additionalProperties":false,"properties":{"path":{"type":"string"}}},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::Remember => json!({
                "name":"remember","description":"Append a bounded note to workspace cross-session auto memory (.veyl-memory/MEMORY.md)",
                "inputSchema":{"type":"object","required":["note"],"additionalProperties":false,"properties":{"note":{"type":"string","minLength":1,"maxLength":2000}}},
                "annotations":{"readOnlyHint":false,"destructiveHint":false}
            }),
            Self::ChezmoiInspect => json!({
                "name":"chezmoi_inspect","description":"Read-only chezmoi ownership and generated-header check for an approved path. Never runs chezmoi apply or edits files.",
                "inputSchema":{"type":"object","required":["path"],"additionalProperties":false,"properties":{"path":{"type":"string"}}},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::ProjectSkillsList => json!({
                "name":"list_skills","description":"List project skills discovered under .agents/skills, .claude/skills, or .veyl/skills in the granted workspace",
                "inputSchema":{"type":"object","additionalProperties":false},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::ProjectSkillLoad => json!({
                "name":"load_skill","description":"Load instructions for one workspace skill listed by list_skills without executing it",
                "inputSchema":{"type":"object","required":["name"],"additionalProperties":false,"properties":{"name":{"type":"string"},"max_bytes":{"type":"integer","minimum":1,"maximum":200000,"default":65536}}},
                "annotations":{"readOnlyHint":true,"destructiveHint":false}
            }),
            Self::ServiceStatus => {
                json!({"name":"service_status","description":"Inspect the Veyl systemd user unit","inputSchema":{"type":"object","additionalProperties":false}})
            }
            Self::ListDirectory => json!({
                "name": "list_directory",
                "description": "List files and subdirectories with type, size, and modification timestamps",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Relative directory path (default: current workspace)"},
                        "recursive": {"type": "boolean", "default": false},
                        "show_hidden": {"type": "boolean", "default": false},
                        "max_items": {"type": "integer", "default": 200}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "destructiveHint": false }
            }),
            Self::DirectoryTree => json!({
                "name": "directory_tree",
                "description": "Get recursive directory structure as a nested JSON tree",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Relative directory path (default: current workspace)"},
                        "max_depth": {"type": "integer", "default": 4, "maximum": 10}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "destructiveHint": false }
            }),
            Self::FileInfo => json!({
                "name": "file_info",
                "description": "Get detailed metadata for a file or directory (size, permissions, mtime, sha256)",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Relative file or directory path"}
                    },
                    "required": ["path"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "destructiveHint": false }
            }),
            Self::EditFile => json!({
                "name": "edit_file",
                "description": "Apply a single exact replacement or 1–64 sequential exact edits atomically to one file. Batch targets must be unique unless replace_all is true. Optional SHA-256 guard and dry_run preview of resulting checksum.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path within current scope"},
                        "target": {"type": "string", "minLength": 1},
                        "replacement": {"type": "string"},
                        "replace_all": {"type": "boolean", "default": false},
                        "edits": {"type":"array","minItems":1,"maxItems":64,"items":{
                            "type":"object","properties":{
                                "old_text":{"type":"string","minLength":1},
                                "new_text":{"type":"string"},
                                "replace_all":{"type":"boolean","default":false}
                            },"required":["old_text","new_text"],"additionalProperties":false
                        }},
                        "expected_sha256":{"type":"string","pattern":"^[0-9a-fA-F]{64}$"},
                        "dry_run":{"type":"boolean","default":false}
                    },
                    "required": ["path"],
                    "oneOf":[{"required":["target","replacement"],"not":{"required":["edits"]}},
                             {"required":["edits"],"not":{"anyOf":[{"required":["target"]},{"required":["replacement"]},{"required":["replace_all"]}]}}],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::CreateDirectory => json!({
                "name": "create_directory",
                "description": "Create a directory and any necessary parent directories",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Directory path to create"}
                    },
                    "required": ["path"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::GitStatus => json!({
                "name": "git_status",
                "description": "Show structured git working tree status within an approved workspace",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "destructiveHint": false }
            }),
            Self::GitDiff => json!({
                "name": "git_diff",
                "description": "Show unstaged or staged git diff within an approved workspace",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "staged": {"type": "boolean", "default": false},
                        "file": {"type": "string"}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "destructiveHint": false }
            }),
            Self::GitLog => json!({
                "name": "git_log",
                "description": "Show recent git commit history within an approved workspace",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "count": {"type": "integer", "default": 10, "minimum": 1, "maximum": 500}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "destructiveHint": false }
            }),
            Self::GitAdd => json!({
                "name": "git_add",
                "description": "Stage files for commit inside an approved repository",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "files": {"type": "array", "items": {"type": "string"}, "maxItems": 64},
                        "all": {"type": "boolean", "default": true}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::GitCommit => json!({
                "name": "git_commit",
                "description": "Create a local commit inside an approved repository",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "message": {"type": "string", "minLength": 1, "maxLength": 8192},
                        "path": {"type": "string"},
                        "stage_all": {"type": "boolean", "default": true}
                    },
                    "required": ["message"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::GitBranch => json!({
                "name": "git_branch",
                "description": "List, create, or switch local git branches",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "action": {"type": "string", "enum": ["list", "create", "switch", "create-and-switch"], "default": "list"},
                        "name": {"type": "string"}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::GitCheckout => json!({
                "name": "git_checkout",
                "description": "Switch the local repository to an existing branch",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "branch": {"type": "string"}
                    },
                    "required": ["branch"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::GitRestore => json!({
                "name": "git_restore",
                "description": "Restore tracked files to HEAD or a revision (requires confirm=true)",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "files": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 64},
                        "source": {"type": "string", "default": "HEAD"},
                        "confirm": {"type": "boolean"}
                    },
                    "required": ["files"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::GitStash => json!({
                "name": "git_stash",
                "description": "List, push, pop, or apply git stash entries",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "action": {"type": "string", "enum": ["list", "push", "pop", "apply"], "default": "list"},
                        "message": {"type": "string"}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::GitReset => json!({
                "name": "git_reset",
                "description": "Move HEAD cleanly (hard mode discards working changes and requires confirm=true)",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "mode": {"type": "string", "enum": ["soft", "mixed", "hard"], "default": "mixed"},
                        "ref": {"type": "string", "default": "HEAD"},
                        "confirm": {"type": "boolean"}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::GitPull => json!({
                "name": "git_pull",
                "description": "Pull updates from a configured remote (requires YOLO mode and confirm=true)",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "remote": {"type": "string", "default": "origin"},
                        "branch": {"type": "string"},
                        "confirm": {"type": "boolean"}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            Self::GitPush => json!({
                "name": "git_push",
                "description": "Push local commits to a configured remote (requires YOLO mode and confirm=true)",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "remote": {"type": "string", "default": "origin"},
                        "branch": {"type": "string"},
                        "set_upstream": {"type": "boolean", "default": false},
                        "confirm": {"type": "boolean"}
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": true }
            }),
            _ => self.job_schema(),
        }
    }

    fn job_schema(self) -> Value {
        let id = json!({"type":"string","pattern":"^[0-9a-f]{32}$"});
        let profile = json!({"type":"string"});
        let (name, description, properties, required, read_only) = match self {
            Self::StartJob | Self::JobStart => (
                if self == Self::StartJob {
                    "start_job"
                } else {
                    "job_start"
                },
                "Start a configured job profile in the client's root",
                json!({
                    "profile": profile,
                    "request_id": {"type": "string", "description": "Optional client-assigned deduplication key"}
                }),
                json!(["profile"]),
                false,
            ),
            Self::RunCommand => (
                "run_command",
                "Run a configured command for up to two seconds and return its outcome",
                json!({"profile":profile,"argv":{"type":"array","minItems":1,"maxItems":33,"items":{"type":"string","maxLength":1024}}}),
                json!([]),
                false,
            ),
            Self::ExecCommand => (
                "exec_command",
                "Start a mode-confined supervised command; return status and bounded output, or a durable job ID for continued polling",
                json!({
                    "command": {"type": "string", "description": "Shell command line to execute"},
                    "argv": {"type": "array", "items": {"type": "string"}},
                    "request_id": {"type": "string", "description": "Optional client-scoped deduplication key"},
                    "cwd": {"type": "string", "description": "Working directory relative to root"},
                    "timeout_seconds": {"type": "integer", "default": 30, "minimum": 1, "maximum": 300}
                }),
                json!([]),
                false,
            ),
            Self::JobWait => (
                "job_wait",
                "Wait for a job to reach completion without busy-polling",
                json!({
                    "job_id": id,
                    "timeout_seconds": {"type": "integer", "default": 10, "maximum": 60}
                }),
                json!(["job_id"]),
                true,
            ),
            Self::TaskRun => (
                "task_run",
                "Start a mode-confined durable task with an optional deduplication key; use job_status, job_wait, job_logs or job_cancel to continue",
                json!({
                    "command": {"type": "string", "description": "Command line to execute"},
                    "argv": {"type": "array", "items": {"type": "string"}},
                    "request_id": {"type": "string", "description": "Client-assigned deduplication key"},
                    "cwd": {"type": "string", "description": "Working directory relative to root"},
                    "ephemeral_worktree": {"type": "boolean", "default": false, "description": "Run the task in a disposable isolated Git worktree"},
                    "cpu_percent": {"type": "integer", "minimum": 10, "maximum": 1600},
                    "memory_bytes": {"type": "integer", "minimum": 16777216, "maximum": 17179869184_u64},
                    "max_output_bytes": {"type": "integer", "minimum": 1, "maximum": 16777216},
                    "head_tail": {"type": "boolean", "default": false, "description": "Reserve up to 4096 bytes within the stream cap for a terminal suffix; use job_logs tail=true"},
                    "wait_seconds": {"type": "integer", "default": 15, "minimum": 0, "maximum": 20},
                    "timeout_seconds": {"type": "integer", "default": 120, "minimum": 1, "maximum": 300}
                }),
                json!([]),
                false,
            ),
            Self::ProcessStart => (
                self.name(),
                "Start an explicitly approved persistent pipe or PTY session. Use process_input, job_status, job_logs and job_cancel with the returned job_id.",
                json!({
                    "profile": {"type": "string"},
                    "request_id": {"type": "string"},
                    "timeout_seconds": {"type": "integer", "minimum": 1, "maximum": 300}
                }),
                json!(["profile"]),
                false,
            ),
            Self::ProcessInput => (
                self.name(),
                "Send up to 4096 UTF-8 bytes or EOF (PTY hangup) with the current sequence. Supply job_id alone to query the sequence after reconnect or uncertain delivery.",
                json!({
                    "job_id": id,
                    "sequence": {"type": "integer", "minimum": 0},
                    "data": {"type": "string", "minLength": 1, "maxLength": 4096},
                    "eof": {"type": "boolean", "const": true}
                }),
                json!(["job_id"]),
                false,
            ),
            Self::ProcessResize => (
                self.name(),
                "Resize an owned PTY session.",
                json!({"job_id": id, "rows": {"type":"integer", "minimum":1, "maximum":512}, "cols": {"type":"integer", "minimum":1, "maximum":512}}),
                json!(["job_id", "rows", "cols"]),
                false,
            ),
            Self::ShellStatus => (
                self.name(),
                "Inspect owned persistent process sessions.",
                json!({"job_id": id}),
                json!([]),
                true,
            ),
            Self::ShellReset => (
                self.name(),
                "Cancel an owned persistent process session and start one fresh instance of its original profile.",
                json!({"job_id": id}),
                json!(["job_id"]),
                false,
            ),
            Self::JobStatus => (
                "job_status",
                "Get the current receipt for an owned job",
                json!({"job_id":id}),
                json!(["job_id"]),
                true,
            ),
            Self::JobLogs => (
                "job_logs",
                "Read bounded logs for an owned job. For incremental reads, advance stdout_offset and stderr_offset independently using next_stdout_offset and next_stderr_offset.",
                json!({
                    "job_id": id,
                    "offset": {"type": "integer", "minimum": 0, "description": "Legacy shared byte offset; do not combine with independent offsets"},
                    "stdout_offset": {"type": "integer", "minimum": 0, "description": "Stdout byte offset; defaults to zero"},
                    "stderr_offset": {"type": "integer", "minimum": 0, "description": "Stderr byte offset; defaults to zero"},
                    "max_bytes": {"type": "integer", "default": 4096, "minimum": 0, "maximum": 65536},
                    "encoding": {"type": "string", "enum": ["utf8", "base64"], "default": "utf8"},
                    "tail": {"type": "boolean", "default": false, "description": "Read terminal suffix of an opt-in head_tail job, without cursors"}
                }),
                json!(["job_id"]),
                true,
            ),
            Self::CancelJob | Self::JobCancel => (
                if self == Self::CancelJob {
                    "cancel_job"
                } else {
                    "job_cancel"
                },
                "Request cancellation of an owned job",
                json!({"job_id":id}),
                json!(["job_id"]),
                false,
            ),
            Self::ListJobs => (
                "list_jobs",
                "List owned jobs with an optional continuation cursor",
                json!({"cursor":id}),
                json!([]),
                true,
            ),
            _ => unreachable!("only job tools use the job schema"),
        };
        let mut schema = json!({
            "type":"object", "properties":properties, "required":required, "additionalProperties":false
        });
        if self == Self::RunCommand {
            schema["oneOf"] = json!([{"required":["profile"]},{"required":["argv"]}]);
        }
        json!({"name":name,"description":description,"inputSchema":schema,
            "annotations":{"readOnlyHint":read_only,"destructiveHint":!read_only}})
    }
}

pub fn tool_text(is_error: bool, text: &str) -> Value {
    json!({ "content": [{"type": "text", "text": text}], "isError": is_error })
}

impl Tool {
    fn goal_schema(self) -> Value {
        let id = json!({"type":"string","pattern":"^[0-9a-f]{32}$"});
        let text = json!({"type":"string"});
        let string_array = json!({"type":"array","items":{"type":"string"}});
        let criteria = json!({"type":"array","minItems":1,"maxItems":32,"items":{
            "type":"object","properties":{"description":text,"evidence":text},
            "required":["description"],"additionalProperties":false
        }});
        fn tasks(depth: usize) -> Value {
            let mut properties = json!({"id":{"type":"string"},"description":{"type":"string"},
                                        "completed":{"type":"boolean"}});
            if depth > 1 {
                properties["subtasks"] = tasks(depth - 1);
            }
            json!({"type":"array","items":{"type":"object","properties":properties,
                   "required":["id","description"],"additionalProperties":false}})
        }
        let revision = json!({"type":"integer","minimum":1});
        let (description, properties, required) = match self {
            Self::GoalList => (
                "List the client's durable goals.",
                json!({"cursor":id}),
                json!([]),
            ),
            Self::GoalGet => (
                "Read the current goal, revision, roadmap, evidence and checkpoints.",
                json!({"goal_id":id}),
                json!(["goal_id"]),
            ),
            Self::GoalNext => (
                "Read the next actionable roadmap item, blockers and latest handoff.",
                json!({"goal_id":id}),
                json!(["goal_id"]),
            ),
            Self::GoalCreate => (
                "Create a persistent goal. Reuse request_id to safely retry the same creation.",
                json!({"description":text,"request_id":text,"acceptance_criteria":criteria,
                    "require_review":{"type":"boolean","default":false,"description":"Require a separately prepared independent check and local operator signoff before completion"},
                       "roadmap":tasks(3)}),
                json!(["description", "request_id", "acceptance_criteria"]),
            ),
            Self::GoalUpdate => (
                "Replace supplied progress fields using the current goal revision. Verify ownership before linking any durable jobs.",
                json!({"goal_id":id,"revision":revision,"state":{"enum":["running","blocked","failed"]},
                    "acceptance_criteria":criteria,"roadmap":tasks(3),"active_task":text,"progress":text,
                    "decisions":string_array,"findings":string_array,"blockers":string_array,
                    "evidence":string_array,"jobs":string_array}),
                json!(["goal_id", "revision"]),
            ),
            Self::GoalCheckpoint => (
                "Save a compact durable handoff for a later AI session.",
                json!({"goal_id":id,"revision":revision,"handoff":{"type":"object",
                    "properties":{"completed_work":text,"outstanding_work":text,"files":string_array,
                        "commits":string_array,"jobs":string_array,"test_results":text,"next_action":text},
                    "required":["completed_work","outstanding_work","test_results","next_action"],
                    "additionalProperties":false}}),
                json!(["goal_id", "revision", "handoff"]),
            ),
            _ => {
                let operation = match self {
                    Self::GoalPause => "Pause this goal.",
                    Self::GoalResume => "Resume this goal after resolving its blockers.",
                    Self::GoalComplete => {
                        "Complete this goal after recording evidence for all criteria and completing its roadmap."
                    }
                    Self::GoalCancel => "Cancel this goal.",
                    _ => unreachable!(),
                };
                (
                    operation,
                    json!({"goal_id":id,"revision":revision}),
                    json!(["goal_id", "revision"]),
                )
            }
        };
        let read = self.action() == Action::GoalRead;
        json!({"name":self.name(),"description":description,"inputSchema":{"type":"object",
               "properties":properties,"required":required,"additionalProperties":false},
               "annotations":{"readOnlyHint":read,"destructiveHint":false}})
    }
}
