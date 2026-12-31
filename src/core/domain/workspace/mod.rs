//! Dominio de workspace, portado de `OpenConfApp/src/domain/workspace`.

pub mod changes;
pub mod config;
pub mod git;
pub mod grouping;
pub mod labels;
pub mod navigation;
pub mod pull_request;
pub mod wizard;

pub use changes::{
    ChangesSummary, DiffHighlight, DiffLine, DiffLineKind, FILE_CONTENT_LIMIT, FileChange,
    FileChangeStatus, FileChangeSummary, FileContent, FileContentKind, FileEntryType, FilePayload,
    FileTreeEntry, change_status_code, change_status_label, decode_file_content,
    file_directory, file_display_name, is_turn_end_event, parse_patch, sort_file_entries,
    summarize_changes,
};
pub use config::{ConfigReloadInput, McpDiff, config_needs_reload, diff_mcps, same_set};
pub use git::{
    AheadBehind, COMMIT_DIFF_LIMIT, CommitCheck, GitCommit, GitCommitResult, GitFileEntry,
    GitFileStatus, GitLineStat, GitMergeResult, GitMergeStatus, GitPushResult, GitPushTarget,
    GitStatus, GitStatusRaw, GitUntrackedStat, StatusTotals, build_git_status, check_commit,
    commit_message_prompt, git_file_status_code, git_file_status_label, parse_ahead_behind,
    parse_numstat, parse_porcelain_status, push_target, staged_files, status_totals,
    unstaged_files,
};
pub use grouping::{WorkspaceGroup, group_workspaces_by_repo};
pub use labels::workspace_mode_label;
pub use navigation::cycle_workspace_index;
pub use pull_request::{
    ChecksSummary, DraftCommit, DraftPullRequestInput, GhStatus, PullRequestCheck,
    PullRequestComment, PullRequestBody, PullRequestInfo, PullRequestReview, ReviewPromptInput,
    build_review_prompt, checks_summary, draft_pull_request, failed_checks, passed_checks,
    pending_checks, pr_state_label,
};
pub use wizard::{
    WizardMode, WizardStepInput, can_continue, default_branch, default_worktree_path,
    path_conflicts, principal_conflicts, quick_profile_id, slugify, workspace_name_error,
};
