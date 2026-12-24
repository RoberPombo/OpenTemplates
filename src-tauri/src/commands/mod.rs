//! Comandos Tauri agrupados por área. `mod.rs` conserva la API pública que
//! espera `lib.rs` (`commands::bootstrap`, etc.) mediante reexports.

pub(crate) mod common;
mod features;
mod git_gh;
mod library;
mod lifecycle;
mod preview;
mod profiles;
mod repos;
mod session_files;
mod settings;
#[cfg(test)]
mod tests;
mod workspaces;

pub use features::{
    __cmd__delete_feature, __cmd__feature_artifacts, __cmd__feature_delete_preview,
    __cmd__list_features, __cmd__provision_feature, __cmd__save_feature,
    __cmd__write_feature_artifact, __tauri_command_name_delete_feature,
    __tauri_command_name_feature_artifacts, __tauri_command_name_feature_delete_preview,
    __tauri_command_name_list_features, __tauri_command_name_provision_feature,
    __tauri_command_name_save_feature, __tauri_command_name_write_feature_artifact, delete_feature,
    feature_artifacts, feature_delete_preview, list_features, provision_feature, save_feature,
    write_feature_artifact,
};
pub use git_gh::{
    __cmd__gh_issue_list, __cmd__gh_pr_checks, __cmd__gh_pr_create, __cmd__gh_pr_view,
    __cmd__gh_status, __cmd__git_commit, __cmd__git_commits, __cmd__git_diff,
    __cmd__git_merge_worktree, __cmd__git_push, __cmd__git_stage, __cmd__git_status,
    __cmd__git_unstage, __tauri_command_name_gh_issue_list, __tauri_command_name_gh_pr_checks,
    __tauri_command_name_gh_pr_create, __tauri_command_name_gh_pr_view,
    __tauri_command_name_gh_status, __tauri_command_name_git_commit,
    __tauri_command_name_git_commits, __tauri_command_name_git_diff,
    __tauri_command_name_git_merge_worktree, __tauri_command_name_git_push,
    __tauri_command_name_git_stage, __tauri_command_name_git_status,
    __tauri_command_name_git_unstage, gh_issue_list, gh_pr_checks, gh_pr_create, gh_pr_view,
    gh_status, git_commit, git_commits, git_diff, git_merge_worktree, git_push, git_stage,
    git_status, git_unstage,
};
pub use library::{
    __cmd__bootstrap, __cmd__list_available_models, __cmd__list_library, __cmd__list_mcps,
    __cmd__list_skills, __tauri_command_name_bootstrap, __tauri_command_name_list_available_models,
    __tauri_command_name_list_library, __tauri_command_name_list_mcps,
    __tauri_command_name_list_skills, bootstrap, list_available_models, list_library, list_mcps,
    list_skills,
};
pub use lifecycle::{
    __cmd__context_candidates, __cmd__context_lease_set, __cmd__context_runtime_status,
    __cmd__delete_contexts, __cmd__repair_workspace, __cmd__start_profile, __cmd__start_workspace,
    __cmd__stop_workspace, __cmd__workspace_log, __cmd__workspace_status, __cmd__worktree_status,
    __tauri_command_name_context_candidates, __tauri_command_name_context_lease_set,
    __tauri_command_name_context_runtime_status, __tauri_command_name_delete_contexts,
    __tauri_command_name_repair_workspace, __tauri_command_name_start_profile,
    __tauri_command_name_start_workspace, __tauri_command_name_stop_workspace,
    __tauri_command_name_workspace_log, __tauri_command_name_workspace_status,
    __tauri_command_name_worktree_status, context_candidates, context_lease_set,
    context_runtime_status, delete_contexts, repair_workspace, start_profile, start_workspace,
    stop_workspace, workspace_log, workspace_status, worktree_status,
};
pub use preview::{
    __cmd__open_external, __cmd__preview_probe, __cmd__preview_proxy_start,
    __cmd__preview_proxy_stop, __tauri_command_name_open_external,
    __tauri_command_name_preview_probe, __tauri_command_name_preview_proxy_start,
    __tauri_command_name_preview_proxy_stop, open_external, preview_probe, preview_proxy_start,
    preview_proxy_stop,
};
pub use profiles::{
    __cmd__delete_profile, __cmd__delete_subprofile, __cmd__duplicate_profile,
    __cmd__list_profiles, __cmd__list_provider_ids, __cmd__list_subprofiles,
    __cmd__machine_agents_md, __cmd__profile_agents_md, __cmd__profile_global_agents_md,
    __cmd__repo_agents_md, __cmd__save_machine_agents_md, __cmd__save_profile,
    __cmd__save_profile_agents_md, __cmd__save_profile_global_agents_md,
    __cmd__save_repo_agents_md, __cmd__save_subprofile, __tauri_command_name_delete_profile,
    __tauri_command_name_delete_subprofile, __tauri_command_name_duplicate_profile,
    __tauri_command_name_list_profiles, __tauri_command_name_list_provider_ids,
    __tauri_command_name_list_subprofiles, __tauri_command_name_machine_agents_md,
    __tauri_command_name_profile_agents_md, __tauri_command_name_profile_global_agents_md,
    __tauri_command_name_repo_agents_md, __tauri_command_name_save_machine_agents_md,
    __tauri_command_name_save_profile, __tauri_command_name_save_profile_agents_md,
    __tauri_command_name_save_profile_global_agents_md, __tauri_command_name_save_repo_agents_md,
    __tauri_command_name_save_subprofile, delete_profile, delete_subprofile, duplicate_profile,
    list_profiles, list_provider_ids, list_subprofiles, machine_agents_md, profile_agents_md,
    profile_global_agents_md, repo_agents_md, save_machine_agents_md, save_profile,
    save_profile_agents_md, save_profile_global_agents_md, save_repo_agents_md, save_subprofile,
};
pub use repos::{
    __cmd__add_repo, __cmd__detect_bootstrap_candidates, __cmd__list_repos, __cmd__refresh_repo,
    __cmd__remove_repo, __cmd__update_repo_profile, __tauri_command_name_add_repo,
    __tauri_command_name_detect_bootstrap_candidates, __tauri_command_name_list_repos,
    __tauri_command_name_refresh_repo, __tauri_command_name_remove_repo,
    __tauri_command_name_update_repo_profile, add_repo, detect_bootstrap_candidates, list_repos,
    refresh_repo, remove_repo, update_repo_profile,
};
pub use session_files::{
    __cmd__begin_session_file, __cmd__read_text_file, __cmd__write_text_file,
    __tauri_command_name_begin_session_file, __tauri_command_name_read_text_file,
    __tauri_command_name_write_text_file, begin_session_file, read_text_file, write_text_file,
};
pub use settings::{
    __cmd__get_settings, __cmd__resources, __cmd__save_settings, __tauri_command_name_get_settings,
    __tauri_command_name_resources, __tauri_command_name_save_settings, get_settings, resources,
    save_settings,
};
pub use workspaces::{
    __cmd__create_workspace, __cmd__delete_workspace, __cmd__reapply_profile,
    __cmd__save_worktree_md, __cmd__set_workspace_disabled, __cmd__update_workspace,
    __cmd__update_workspace_profile, __cmd__worktree_md, __tauri_command_name_create_workspace,
    __tauri_command_name_delete_workspace, __tauri_command_name_reapply_profile,
    __tauri_command_name_save_worktree_md, __tauri_command_name_set_workspace_disabled,
    __tauri_command_name_update_workspace, __tauri_command_name_update_workspace_profile,
    __tauri_command_name_worktree_md, create_workspace, delete_workspace, reapply_profile,
    save_worktree_md, set_workspace_disabled, update_workspace, update_workspace_profile,
    worktree_md,
};
