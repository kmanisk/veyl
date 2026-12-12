//! Portable native tool catalog: names, wire schemas, capability/action mapping.

use serde_json::{Value, json};

use super::capability::Action;

#[path = "tool_schemas.rs"]
mod schemas;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Tool {
    ReadFile,
    CosRead,
    CosFind,
    ViewImage,
    ProjectCheckpoint,
    BatchRead,
    WorkerInbox,
    SshProject,
    SshProjectMutate,
    SshProjectJob,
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
    pub const ALL: [Self; 102] = [
        Self::ReadFile,
        Self::CosRead,
        Self::CosFind,
        Self::ViewImage,
        Self::ProjectCheckpoint,
        Self::BatchRead,
        Self::WorkerInbox,
        Self::SshProject,
        Self::SshProjectMutate,
        Self::SshProjectJob,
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
        if name == "write_stdin" {
            return Some(Self::CosWriteStdin);
        }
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
            Self::SshProject => "ssh_project",
            Self::SshProjectMutate => "ssh_project_mutate",
            Self::SshProjectJob => "ssh_project_job",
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
            Self::SshProject => Action::SshProject,
            Self::SshProjectMutate => Action::SshProjectMutate,
            Self::SshProjectJob => Action::SshProjectJob,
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
            Self::CosUpdatePlan
            | Self::CosSessionFinish
            | Self::CosUsage
            | Self::CosAgents
            | Self::CosCodeMode
            | Self::CosAskUser
            | Self::CosUserRequestStatus => Action::ProjectCheckpoint,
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
        matches!(
            self,
            Self::CosUpdatePlan
                | Self::CosSessionFinish
                | Self::CosUsage
                | Self::CosAgents
                | Self::CosAskUser
                | Self::CosUserRequestStatus
        )
    }

    pub fn in_yolo_preset(self, jobs: bool, skills: bool) -> bool {
        if self.is_rewind()
            || self.is_cos_session()
            || matches!(self, Self::CosCodeMode | Self::CosSaveImage)
            || matches!(
                self,
                Self::CosRead
                    | Self::CosFind
                    | Self::CosApplyPatch
                    | Self::CosExecCommand
                    | Self::CosWriteStdin
            )
        {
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
        // The embedded documents are trusted compile-time data. The catalog
        // test validates every variant; malformed caller input never reaches
        // this parser. Return owned values for per-client schema amendments.
        serde_json::from_str(schemas::document(self)).expect("invalid built-in tool schema")
    }
}

pub fn tool_text(is_error: bool, text: &str) -> Value {
    json!({ "content": [{"type": "text", "text": text}], "isError": is_error })
}

#[cfg(test)]
mod schema_tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn builtin_schema_catalog_is_complete_and_independently_owned() {
        let mut names = BTreeSet::new();
        let mut without_annotations = BTreeSet::new();
        for tool in Tool::ALL {
            let original = tool.schema();
            assert_eq!(original["name"], tool.name());
            assert!(names.insert(tool.name()));
            assert!(original["description"].is_string());
            assert_eq!(original["inputSchema"]["type"], "object");
            match original.get("annotations") {
                Some(annotations) => assert!(annotations.is_object()),
                None => {
                    without_annotations.insert(tool.name());
                }
            }
            let mut amended = tool.schema();
            amended["description"] = "client-specific amendment".into();
            amended["inputSchema"]["additionalProperties"] = true.into();
            assert_eq!(tool.schema(), original);
        }
        assert_eq!(names.len(), Tool::ALL.len());
        assert!(
            without_annotations.is_empty(),
            "missing MCP annotations: {without_annotations:?}"
        );
        for tool in [
            Tool::SearchFiles,
            Tool::GitInspect,
            Tool::SystemInfo,
            Tool::ServiceStatus,
            Tool::UpstreamsList,
        ] {
            let schema = tool.schema();
            assert_eq!(schema["annotations"]["readOnlyHint"], true);
            assert_eq!(schema["annotations"]["destructiveHint"], false);
        }
        let upstream_call = Tool::UpstreamsCall.schema();
        assert_eq!(upstream_call["annotations"]["readOnlyHint"], false);
        assert_eq!(upstream_call["annotations"]["destructiveHint"], true);
        assert_eq!(upstream_call["annotations"]["openWorldHint"], true);
        assert_eq!(upstream_call["annotations"]["idempotentHint"], false);
    }
}
