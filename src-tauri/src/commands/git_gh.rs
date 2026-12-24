//! Comandos de git y GitHub para el panel de cambios y pull requests.

use crate::git;
use crate::model::{
    CreatePullRequestInput, GhStatus, GitCommitResult, GitCommitSummary, GitHubIssue,
    GitMergeResult, GitPushResult, GitStatusOutput, PullRequestCheck, PullRequestInfo,
};
use std::path::Path;

/// Estado del árbol de trabajo para el panel de commit (salida cruda de git).
#[tauri::command]
pub fn git_status(project_path: String) -> Result<GitStatusOutput, String> {
    git::status(Path::new(&project_path))
}

/// Prepara ficheros concretos y devuelve el estado ya actualizado.
#[tauri::command]
pub fn git_stage(project_path: String, paths: Vec<String>) -> Result<GitStatusOutput, String> {
    let repo = Path::new(&project_path);
    git::stage(repo, &paths)?;
    git::status(repo)
}

/// Quita ficheros del índice y devuelve el estado ya actualizado.
#[tauri::command]
pub fn git_unstage(project_path: String, paths: Vec<String>) -> Result<GitStatusOutput, String> {
    let repo = Path::new(&project_path);
    git::unstage(repo, &paths)?;
    git::status(repo)
}

/// Diff unificado; `staged` decide entre el índice y el árbol de trabajo.
#[tauri::command]
pub fn git_diff(project_path: String, staged: bool) -> Result<String, String> {
    git::diff(Path::new(&project_path), staged)
}

/// Aplica los cambios del worktree de una corrida sobre el workspace.
#[tauri::command]
pub fn git_merge_worktree(
    destination: String,
    source: String,
    base: Option<String>,
) -> Result<GitMergeResult, String> {
    git::merge_worktree(Path::new(&destination), Path::new(&source), base.as_deref())
}

#[tauri::command]
pub fn git_commit(project_path: String, message: String) -> Result<GitCommitResult, String> {
    git::commit(Path::new(&project_path), &message)
}

#[tauri::command]
pub fn git_push(
    project_path: String,
    branch: String,
    set_upstream: bool,
) -> Result<GitPushResult, String> {
    git::push(Path::new(&project_path), &branch, set_upstream)
}

#[tauri::command]
pub fn git_commits(
    project_path: String,
    base: String,
    limit: Option<usize>,
) -> Result<Vec<GitCommitSummary>, String> {
    git::commits(Path::new(&project_path), &base, limit)
}

#[tauri::command]
pub fn gh_status() -> GhStatus {
    crate::gh::status()
}

#[tauri::command]
pub fn gh_pr_view(project_path: String) -> Result<Option<PullRequestInfo>, String> {
    crate::gh::pr_view(Path::new(&project_path))
}

#[tauri::command]
pub fn gh_pr_checks(project_path: String) -> Result<Vec<PullRequestCheck>, String> {
    crate::gh::pr_checks(Path::new(&project_path))
}

#[tauri::command]
pub fn gh_pr_create(input: CreatePullRequestInput) -> Result<String, String> {
    crate::gh::pr_create(&input)
}

#[tauri::command]
pub fn gh_issue_list(
    project_path: String,
    search: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<GitHubIssue>, String> {
    crate::gh::issue_list(Path::new(&project_path), search.as_deref(), limit)
}
