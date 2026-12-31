//! Panel de cambios/git y pull request desde la UI.
//!
//! Las funciones síncronas de este módulo llaman a los comandos de
//! `commands::git_gh` y traducen sus resultados al modelo puro de
//! `core::domain::workspace` antes de pintarlos en Slint. El puente las lanza
//! en `spawn_blocking` para no bloquear el hilo de UI.

use crate::core::commands::git_gh;
use crate::core::domain::workspace::changes::{
    DiffLine, DiffLineKind, file_directory, file_display_name, parse_patch,
};
use crate::core::domain::workspace::git::{
    CommitCheck, GitCommit, GitFileEntry, GitFileStatus, GitMergeResult, GitMergeStatus,
    GitStatus, GitStatusRaw, GitUntrackedStat as DomainUntrackedStat, check_commit,
    git_file_status_code, git_file_status_label, push_target, status_totals,
};
use crate::core::domain::workspace::pull_request::{
    DraftCommit, DraftPullRequestInput, GhStatus, PullRequestCheck,
    PullRequestInfo, checks_summary, draft_pull_request, pr_state_label,
};
use crate::core::domain::workspace::git::build_git_status;
use crate::core::model::{
    CreatePullRequestInput, GhStatus as ModelGhStatus, GitCommitSummary,
    GitMergeResult as ModelGitMergeResult, GitStatusOutput, PullRequestCheck as ModelPullRequestCheck,
    PullRequestInfo as ModelPullRequestInfo,
};
use crate::core::state::AppState;
use crate::{ChangesFileItem, CommitItem, DiffLineItem, PullRequestCheckItem};

#[derive(Debug, Clone)]
pub struct ChangesSnapshot {
    pub workspace_id: String,
    pub project_path: String,
    pub status: GitStatus,
    pub commits: Vec<GitCommit>,
}

#[derive(Debug, Clone)]
pub struct DiffView {
    pub staged: bool,
    pub patch: String,
    pub lines: Vec<DiffLine>,
}

impl DiffView {
    pub fn items(&self) -> Vec<DiffLineItem> {
        self.lines.iter().map(diff_line_item).collect()
    }

    pub fn title(&self) -> String {
        if self.staged {
            "Diff preparado".into()
        } else {
            "Diff pendiente (árbol de trabajo)".into()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.patch.trim().is_empty()
    }
}

#[derive(Debug, Clone)]
pub enum CommitOutcome {
    Committed {
        oid: String,
        snapshot: ChangesSnapshot,
    },
    NeedsConfirmation {
        message: String,
        unstaged: Vec<String>,
    },
}

#[derive(Debug, Clone)]
pub struct PushOutcome {
    pub message: String,
    pub snapshot: ChangesSnapshot,
}

#[derive(Debug, Clone)]
pub struct MergeOutcome {
    pub message: String,
    pub result: GitMergeResult,
    pub snapshot: ChangesSnapshot,
}

pub fn workspace_project_path(state: &AppState, workspace_id: &str) -> Result<String, String> {
    let workspaces = state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?;
    let workspace = workspaces
        .iter()
        .find(|workspace| workspace.id == workspace_id)
        .ok_or_else(|| format!("Workspace '{workspace_id}' no existe"))?;
    let path = workspace.project_path.trim();
    if path.is_empty() {
        return Err(format!("El workspace '{workspace_id}' no tiene carpeta."));
    }
    Ok(path.to_string())
}

pub fn status_from_output(output: GitStatusOutput) -> GitStatus {
    let raw = GitStatusRaw {
        branch: output.branch,
        upstream: output.upstream,
        ahead_behind: output.ahead_behind,
        remote: output.remote,
        main_branch: output.main_branch,
        porcelain: output.porcelain,
        numstat: output.numstat,
        untracked_stats: output
            .untracked_stats
            .into_iter()
            .map(|stat| DomainUntrackedStat {
                path: stat.path,
                additions: stat.additions as i64,
                binary: stat.binary,
            })
            .collect(),
    };
    build_git_status(&raw)
}

fn domain_commit(commit: GitCommitSummary) -> GitCommit {
    GitCommit {
        hash: commit.hash,
        subject: commit.subject,
        body: commit.body,
    }
}

fn snapshot_from_output(
    workspace_id: &str,
    project_path: String,
    output: GitStatusOutput,
) -> ChangesSnapshot {
    let status = status_from_output(output);
    let commits = git_gh::git_commits(project_path.clone(), status.main_branch.clone(), Some(20))
        .unwrap_or_default()
        .into_iter()
        .map(domain_commit)
        .collect();
    ChangesSnapshot {
        workspace_id: workspace_id.to_string(),
        project_path,
        status,
        commits,
    }
}

/// Estado completo de git del workspace y commits de la rama actual.
pub fn refresh_changes(
    state: &AppState,
    workspace_id: &str,
) -> Result<ChangesSnapshot, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    let output = git_gh::git_status(project_path.clone())?;
    Ok(snapshot_from_output(workspace_id, project_path, output))
}

pub fn stage(
    state: &AppState,
    workspace_id: &str,
    paths: &[String],
) -> Result<ChangesSnapshot, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    let output = git_gh::git_stage(project_path.clone(), paths.to_vec())?;
    Ok(snapshot_from_output(workspace_id, project_path, output))
}

pub fn unstage(
    state: &AppState,
    workspace_id: &str,
    paths: &[String],
) -> Result<ChangesSnapshot, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    let output = git_gh::git_unstage(project_path.clone(), paths.to_vec())?;
    Ok(snapshot_from_output(workspace_id, project_path, output))
}

pub fn diff_snapshot(
    state: &AppState,
    workspace_id: &str,
    staged: bool,
) -> Result<DiffView, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    let patch = git_gh::git_diff(project_path, staged)?;
    let lines = parse_patch(&patch);
    Ok(DiffView {
        staged,
        patch,
        lines,
    })
}

/// Guarda previa al commit con la comprobación del dominio: mensaje, cambios
/// preparados, conflictos y confirmación de ficheros sin preparar.
pub fn commit(
    state: &AppState,
    workspace_id: &str,
    message: &str,
    confirmed_unstaged: bool,
) -> Result<CommitOutcome, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    let output = git_gh::git_status(project_path.clone())?;
    let status = status_from_output(output);
    match check_commit(&status, message, confirmed_unstaged) {
        CommitCheck::Error {
            needs_confirmation: true,
            error,
            unstaged,
        } => Ok(CommitOutcome::NeedsConfirmation {
            message: error,
            unstaged: unstaged.unwrap_or_default(),
        }),
        CommitCheck::Error {
            needs_confirmation: false,
            error,
            ..
        } => Err(error),
        CommitCheck::Ok { .. } => {
            let result = git_gh::git_commit(project_path, message.trim().to_string())?;
            let snapshot = refresh_changes(state, workspace_id)?;
            Ok(CommitOutcome::Committed {
                oid: result.oid,
                snapshot,
            })
        }
    }
}

pub fn commit_confirmation_text(message: &str, unstaged: &[String]) -> String {
    if unstaged.is_empty() {
        message.to_string()
    } else {
        format!(
            "{message}\nSin preparar (no entrarán): {}",
            unstaged.join(", ")
        )
    }
}

fn domain_merge_result(result: ModelGitMergeResult) -> GitMergeResult {
    let status = match result.status.as_str() {
        "merged" => GitMergeStatus::Merged,
        "empty" => GitMergeStatus::Empty,
        _ => GitMergeStatus::Conflict,
    };
    GitMergeResult {
        status,
        files: result.files as usize,
        additions: result.additions as i64,
        deletions: result.deletions as i64,
        conflicts: result.conflicts,
        message: result.message,
    }
}

pub fn merge_result_text(result: &GitMergeResult) -> String {
    match result.status {
        GitMergeStatus::Merged => format!(
            "Fusionados {} archivo(s) (+{} -{}) desde el worktree.",
            result.files, result.additions, result.deletions
        ),
        GitMergeStatus::Empty => "El worktree de origen no tiene cambios para fusionar.".into(),
        GitMergeStatus::Conflict => {
            let mut text = format!("Conflicto al fusionar {} archivo(s)", result.files);
            if !result.conflicts.is_empty() {
                text.push_str(&format!(": {}", result.conflicts.join(", ")));
            }
            text.push('.');
            if let Some(detail) = result.message.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
                text.push('\n');
                text.push_str(detail);
            }
            text
        }
    }
}

pub fn merge_worktree(
    state: &AppState,
    workspace_id: &str,
    source: &str,
    base: &str,
) -> Result<MergeOutcome, String> {
    let destination = workspace_project_path(state, workspace_id)?;
    let source = source.trim();
    if source.is_empty() {
        return Err("Indica la ruta del worktree de origen.".into());
    }
    let base = base.trim();
    let base = if base.is_empty() {
        None
    } else {
        Some(base.to_string())
    };
    let raw = git_gh::git_merge_worktree(destination, source.to_string(), base)?;
    let result = domain_merge_result(raw);
    let message = merge_result_text(&result);
    let snapshot = refresh_changes(state, workspace_id)?;
    Ok(MergeOutcome {
        message,
        result,
        snapshot,
    })
}

pub fn push_changes(state: &AppState, workspace_id: &str) -> Result<PushOutcome, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    let output = git_gh::git_status(project_path.clone())?;
    let status = status_from_output(output);
    let target = push_target(&status)?;
    let result = git_gh::git_push(project_path, target.branch.clone(), target.set_upstream)?;
    let upstream = result
        .upstream
        .clone()
        .unwrap_or_else(|| format!("{}/{}", result.remote, result.branch));
    let message = if target.set_upstream {
        format!(
            "Rama {} publicada con upstream {} en {}.",
            result.branch, upstream, result.remote
        )
    } else {
        format!("Push de {} a {}.", result.branch, upstream)
    };
    let snapshot = refresh_changes(state, workspace_id)?;
    Ok(PushOutcome { message, snapshot })
}

pub fn gh_status() -> GhStatus {
    domain_gh_status(git_gh::gh_status())
}

fn domain_gh_status(status: ModelGhStatus) -> GhStatus {
    GhStatus {
        installed: status.installed,
        authenticated: status.authenticated,
        version: status.version,
        message: status.message,
        docs_url: status.docs_url,
    }
}

pub fn gh_status_text(status: &GhStatus) -> String {
    if !status.installed {
        return status
            .message
            .clone()
            .unwrap_or_else(|| "GitHub CLI (gh) no está instalado.".into());
    }
    let version = status.version.as_deref().unwrap_or("GitHub CLI");
    if status.authenticated {
        format!("{version} · sesión iniciada")
    } else {
        match status.message.as_deref().map(str::trim) {
            Some(message) if !message.is_empty() => {
                format!("{version} · sin sesión iniciada\n{message}")
            }
            _ => format!("{version} · sin sesión iniciada. Ejecuta `gh auth login`."),
        }
    }
}

fn domain_pull_request(pr: ModelPullRequestInfo) -> PullRequestInfo {
    PullRequestInfo {
        number: pr.number,
        title: pr.title,
        state: pr.state,
        url: pr.url,
        is_draft: pr.is_draft,
        base_branch: pr.base_branch,
        head_branch: pr.head_branch,
        review_decision: pr.review_decision,
        reviews: pr
            .reviews
            .into_iter()
            .map(|review| crate::core::domain::workspace::pull_request::PullRequestReview {
                author: review.author,
                state: review.state,
                body: review.body,
                submitted_at: review.submitted_at,
            })
            .collect(),
        comments: pr
            .comments
            .into_iter()
            .map(|comment| crate::core::domain::workspace::pull_request::PullRequestComment {
                author: comment.author,
                body: comment.body,
                created_at: comment.created_at,
                url: comment.url,
            })
            .collect(),
    }
}

fn domain_check(check: ModelPullRequestCheck) -> PullRequestCheck {
    PullRequestCheck {
        name: check.name,
        state: check.state,
        bucket: check.bucket,
        url: check.url,
        workflow: check.workflow,
    }
}

pub fn pr_view(state: &AppState, workspace_id: &str) -> Result<Option<PullRequestInfo>, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    Ok(git_gh::gh_pr_view(project_path)?.map(domain_pull_request))
}

pub fn pr_text(pr: Option<&PullRequestInfo>) -> String {
    let Some(pr) = pr else {
        return "La rama actual no tiene pull request.".into();
    };
    let mut text = format!(
        "PR #{} · {} · {} ({} → {})",
        pr.number,
        pr.title,
        pr_state_label(&pr.state),
        pr.head_branch,
        pr.base_branch
    );
    if pr.is_draft {
        text.push_str(" · borrador");
    }
    if let Some(decision) = pr
        .review_decision
        .as_deref()
        .map(str::trim)
        .filter(|decision| !decision.is_empty())
    {
        text.push_str(&format!(" · revisión: {decision}"));
    }
    text.push_str(&format!(
        "\n{} revisión(es) · {} comentario(s) · {}",
        pr.reviews.len(),
        pr.comments.len(),
        pr.url
    ));
    text
}

pub fn pr_checks(
    state: &AppState,
    workspace_id: &str,
) -> Result<Vec<PullRequestCheck>, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    Ok(git_gh::gh_pr_checks(project_path)?
        .into_iter()
        .map(domain_check)
        .collect())
}

pub fn checks_summary_text(checks: &[PullRequestCheck]) -> String {
    let summary = checks_summary(checks);
    format!(
        "Checks: {} ok · {} fallo(s) · {} pendiente(s) · {} total",
        summary.passed, summary.failed, summary.pending, summary.total
    )
}

pub fn check_item(check: &PullRequestCheck) -> PullRequestCheckItem {
    let mut parts = Vec::new();
    if let Some(workflow) = check
        .workflow
        .as_deref()
        .map(str::trim)
        .filter(|workflow| !workflow.is_empty())
    {
        parts.push(workflow.to_string());
    }
    parts.push(check.state.clone());
    let detail = parts.join(" · ");
    PullRequestCheckItem {
        name: check.name.clone().into(),
        detail: detail.into(),
        bucket: check.bucket.clone().into(),
        url: check.url.clone().unwrap_or_default().into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftPr {
    pub title: String,
    pub body: String,
    pub base: String,
    pub head: String,
}

pub fn draft_pr(state: &AppState, workspace_id: &str) -> Result<DraftPr, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    let output = git_gh::git_status(project_path.clone())?;
    let status = status_from_output(output);
    let branch = status
        .branch
        .clone()
        .ok_or_else(|| "La rama está desacoplada; no se puede generar un borrador de PR.".to_string())?;
    let base = if status.main_branch.trim().is_empty() {
        "main".to_string()
    } else {
        status.main_branch.clone()
    };
    let commits = git_gh::git_commits(project_path, base.clone(), Some(30))?;
    let drafts: Vec<DraftCommit> = commits
        .iter()
        .map(|commit| DraftCommit {
            subject: commit.subject.as_str(),
            body: if commit.body.trim().is_empty() {
                None
            } else {
                Some(commit.body.as_str())
            },
        })
        .collect();
    let body = draft_pull_request(&DraftPullRequestInput {
        branch: &branch,
        base: &base,
        commits: &drafts,
    });
    Ok(DraftPr {
        title: body.title,
        body: body.body,
        base,
        head: branch,
    })
}

pub fn create_pr(
    state: &AppState,
    workspace_id: &str,
    base: &str,
    head: &str,
    title: &str,
    body: &str,
) -> Result<String, String> {
    let project_path = workspace_project_path(state, workspace_id)?;
    git_gh::gh_pr_create(CreatePullRequestInput {
        project_path,
        base: base.to_string(),
        head: head.to_string(),
        title: title.to_string(),
        body: body.to_string(),
    })
}

impl ChangesSnapshot {
    pub fn file_items(&self) -> Vec<ChangesFileItem> {
        self.status.files.iter().map(file_item).collect()
    }

    pub fn commit_items(&self) -> Vec<CommitItem> {
        self.commits.iter().map(commit_item).collect()
    }

    pub fn summary_text(&self) -> String {
        status_summary(&self.status)
    }

    pub fn totals_text(&self) -> String {
        status_totals_text(&self.status)
    }

    pub fn push_label(&self) -> String {
        push_target(&self.status)
            .map(|target| target.label)
            .unwrap_or_else(|_| "Publicar rama".into())
    }
}

pub fn file_item(file: &GitFileEntry) -> ChangesFileItem {
    let has_worktree_changes = file.status == GitFileStatus::Untracked || file.worktree.is_some();
    let stats = if file.binary {
        "binario".to_string()
    } else {
        format!("+{} -{}", file.additions, file.deletions)
    };
    let state_label = match (file.staged, has_worktree_changes) {
        (true, true) => "preparado y con cambios sin preparar",
        (true, false) => "preparado",
        _ => "sin preparar",
    };
    let directory = file_directory(&file.path);
    let detail = if directory.is_empty() {
        format!(
            "{} · {} · {}",
            git_file_status_label(file.status),
            stats,
            state_label
        )
    } else {
        format!(
            "{} {} · {} · {}",
            directory, git_file_status_label(file.status), stats, state_label
        )
    };
    ChangesFileItem {
        path: file.path.clone().into(),
        name: file_display_name(&file.path).into(),
        directory: directory.into(),
        status_code: git_file_status_code(file.status).into(),
        status_label: git_file_status_label(file.status).into(),
        detail: detail.into(),
        staged: file.staged,
        can_stage: has_worktree_changes,
        can_unstage: file.staged,
    }
}

pub fn status_summary(status: &GitStatus) -> String {
    let mut text = match status.branch.as_deref() {
        Some(branch) => format!("Rama: {branch}"),
        None => "Rama desacoplada".into(),
    };
    if let Some(upstream) = status.upstream.as_deref() {
        text.push_str(&format!(" → {upstream}"));
    }
    if status.ahead > 0 || status.behind > 0 {
        text.push_str(&format!(" · ↑{} ↓{}", status.ahead, status.behind));
    }
    if let Some(remote) = status.remote.as_deref() {
        text.push_str(&format!(" · remoto: {remote}"));
    }
    let main = status.main_branch.trim();
    if !main.is_empty() && status.branch.as_deref() != Some(main) {
        text.push_str(&format!(" · base: {main}"));
    }
    text
}

pub fn status_totals_text(status: &GitStatus) -> String {
    let totals = status_totals(status);
    if totals.files == 0 {
        return "Sin cambios en el árbol de trabajo.".into();
    }
    format!(
        "{} archivo(s) · {} preparado(s) · +{} -{}",
        totals.files, totals.staged, totals.additions, totals.deletions
    )
}

pub fn commit_item(commit: &GitCommit) -> CommitItem {
    let hash: String = commit.hash.chars().take(7).collect();
    let body: String = commit.body.trim().chars().take(160).collect();
    CommitItem {
        hash: hash.into(),
        subject: commit.subject.clone().into(),
        detail: body.into(),
    }
}

pub fn diff_line_item(line: &DiffLine) -> DiffLineItem {
    let (kind, prefix) = match line.kind {
        DiffLineKind::Context => ("context", " "),
        DiffLineKind::Add => ("add", "+"),
        DiffLineKind::Delete => ("delete", "-"),
        DiffLineKind::Hunk => ("hunk", ""),
        DiffLineKind::Meta => ("meta", " "),
    };
    let line_number = match (line.old_line, line.new_line) {
        (Some(old), Some(new)) => format!("{old}:{new}"),
        (Some(old), None) => old.to_string(),
        (None, Some(new)) => new.to_string(),
        (None, None) => String::new(),
    };
    DiffLineItem {
        kind: kind.into(),
        prefix: prefix.into(),
        text: line.text.clone().into(),
        line: line_number.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{Workspace, WorkspaceMode};
    use crate::core::store;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-changes-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn run_git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    fn init_repo(path: &Path) {
        fs::create_dir_all(path).unwrap();
        run_git(path, &["init", "-q"]);
        run_git(path, &["config", "user.name", "test"]);
        run_git(path, &["config", "user.email", "test@example.com"]);
        run_git(path, &["branch", "-M", "main"]);
        fs::write(path.join("readme.md"), "hola\n").unwrap();
        run_git(path, &["add", "."]);
        run_git(path, &["commit", "-q", "-m", "init"]);
    }

    fn add_origin_with_main(repo: &Path, root: &Path) {
        let remote = root.join("origin.git");
        fs::create_dir_all(&remote).unwrap();
        run_git(&remote, &["init", "--bare", "-q"]);
        run_git(
            repo,
            &["remote", "add", "origin", remote.to_string_lossy().as_ref()],
        );
        run_git(repo, &["push", "-q", "-u", "origin", "main"]);
        run_git(
            repo,
            &[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/main",
            ],
        );
    }

    fn state_with_workspace(root: &Path, id: &str, project: &Path) -> AppState {
        let data_dir = root.join("data");
        store::save_workspaces(
            &data_dir,
            &[Workspace {
                id: id.into(),
                name: "Demo".into(),
                project_path: project.to_string_lossy().to_string(),
                mode: WorkspaceMode::Adhoc,
                ..Workspace::default()
            }],
        )
        .unwrap();
        AppState::load(data_dir)
    }

    #[test]
    fn mapea_estado_y_ficheros_de_un_repo_temporal() {
        let root = temp_dir("status");
        let repo = root.join("repo");
        init_repo(&repo);
        fs::write(repo.join("nuevo.txt"), "uno\ndos\n").unwrap();
        fs::write(repo.join("readme.md"), "hola mundo\n").unwrap();
        let state = state_with_workspace(&root, "w1", &repo);

        let snapshot = refresh_changes(&state, "w1").unwrap();
        assert_eq!(snapshot.status.branch.as_deref(), Some("main"));
        assert_eq!(snapshot.status.files.len(), 2);

        let items = snapshot.file_items();
        let nuevo = items
            .iter()
            .find(|item| item.path == "nuevo.txt")
            .expect("nuevo.txt");
        assert_eq!(nuevo.status_code, "?");
        assert_eq!(nuevo.status_label, "sin seguimiento");
        assert!(nuevo.can_stage);
        assert!(!nuevo.can_unstage);
        assert!(nuevo.detail.contains("+2 -0"), "{}", nuevo.detail);

        let readme = items
            .iter()
            .find(|item| item.path == "readme.md")
            .expect("readme.md");
        assert!(readme.can_stage);
        assert!(!readme.can_unstage);
        assert!(snapshot.summary_text().contains("Rama: main"));
        assert!(snapshot.totals_text().contains("2 archivo(s)"));
        assert!(snapshot.totals_text().contains("0 preparado(s)"));

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn prepara_quita_diff_y_commitea_con_confirmacion() {
        let root = temp_dir("commit");
        let repo = root.join("repo");
        init_repo(&repo);
        add_origin_with_main(&repo, &root);
        run_git(&repo, &["switch", "-q", "-c", "feature/commit"]);
        fs::write(repo.join("readme.md"), "hola mundo\n").unwrap();
        fs::write(repo.join("nuevo.txt"), "uno\n").unwrap();
        let state = state_with_workspace(&root, "w1", &repo);

        let staged = stage(&state, "w1", &["readme.md".to_string()]).unwrap();
        let readme = staged
            .file_items()
            .into_iter()
            .find(|item| item.path == "readme.md")
            .unwrap();
        assert!(readme.staged);
        assert!(readme.can_unstage);

        let diff = diff_snapshot(&state, "w1", true).unwrap();
        assert!(diff.patch.contains("+hola mundo"), "{}", diff.patch);
        let items = diff.items();
        assert!(items.iter().any(|line| line.kind == "add" && line.text == "hola mundo"));
        assert!(items.iter().any(|line| line.kind == "delete" && line.text == "hola"));
        assert!(items.iter().any(|line| line.kind == "hunk"));

        let unstaged = unstage(&state, "w1", &["readme.md".to_string()]).unwrap();
        assert!(
            !unstaged
                .file_items()
                .iter()
                .find(|item| item.path == "readme.md")
                .unwrap()
                .staged
        );
        stage(&state, "w1", &["readme.md".to_string()]).unwrap();

        // Queda nuevo.txt sin preparar: el commit pide confirmación.
        let outcome = commit(&state, "w1", "feat: cambia readme", false).unwrap();
        match outcome {
            CommitOutcome::NeedsConfirmation { message, unstaged } => {
                assert!(message.contains("sin preparar"), "{message}");
                assert_eq!(unstaged, vec!["nuevo.txt".to_string()]);
                let warning = commit_confirmation_text(&message, &unstaged);
                assert!(warning.contains("nuevo.txt"));
            }
            CommitOutcome::Committed { .. } => panic!("no debía commitear sin confirmar"),
        }

        let outcome = commit(&state, "w1", "feat: cambia readme", true).unwrap();
        let snapshot = match outcome {
            CommitOutcome::Committed { oid, snapshot } => {
                assert!(!oid.is_empty());
                snapshot
            }
            CommitOutcome::NeedsConfirmation { .. } => panic!("debía commitear confirmado"),
        };
        assert!(snapshot.status.files.iter().any(|file| file.path == "nuevo.txt"));
        assert!(!snapshot.status.files.iter().any(|file| file.path == "readme.md"));
        assert!(
            snapshot
                .commit_items()
                .iter()
                .any(|commit| commit.subject == "feat: cambia readme"),
            "{:?}",
            snapshot.commit_items()
        );

        // Errores previos al commit salen como error de acción.
        let error = commit(&state, "w1", "   ", false).unwrap_err();
        assert!(error.contains("Escribe un mensaje"), "{error}");
        let error = commit(&state, "w1", "feat: nada", false).unwrap_err();
        assert!(error.contains("No hay cambios preparados"), "{error}");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn publica_rama_y_actualiza_upstream() {
        let root = temp_dir("push");
        let repo = root.join("repo");
        init_repo(&repo);
        let remote = root.join("remote.git");
        fs::create_dir_all(&remote).unwrap();
        run_git(&remote, &["init", "--bare", "-q"]);
        run_git(
            &repo,
            &["remote", "add", "origin", remote.to_string_lossy().as_ref()],
        );
        run_git(&repo, &["switch", "-q", "-c", "feature/x"]);
        fs::write(repo.join("nuevo.txt"), "contenido\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-q", "-m", "feat: nuevo"]);
        let state = state_with_workspace(&root, "w1", &repo);

        let outcome = push_changes(&state, "w1").unwrap();
        assert!(outcome.message.contains("publicada"), "{}", outcome.message);
        assert_eq!(
            outcome.snapshot.status.upstream.as_deref(),
            Some("origin/feature/x")
        );
        assert!(outcome.snapshot.push_label().starts_with("Push a "));

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fusiona_worktree_y_resume_resultados() {
        let root = temp_dir("merge");
        let repo = root.join("repo");
        init_repo(&repo);
        let worktree = root.join("worktree");
        run_git(
            &repo,
            &[
                "worktree",
                "add",
                "-b",
                "feature/race",
                worktree.to_string_lossy().as_ref(),
                "main",
            ],
        );
        fs::write(worktree.join("readme.md"), "hola desde race\n").unwrap();
        let state = state_with_workspace(&root, "w1", &repo);

        let empty = merge_worktree(&state, "w1", "   ", "").unwrap_err();
        assert!(empty.contains("worktree de origen"), "{empty}");

        let outcome = merge_worktree(
            &state,
            "w1",
            worktree.to_string_lossy().as_ref(),
            "",
        )
        .unwrap();
        assert_eq!(outcome.result.status, GitMergeStatus::Merged);
        assert!(outcome.message.contains("Fusionados 1 archivo"), "{}", outcome.message);
        assert!(
            outcome
                .snapshot
                .file_items()
                .iter()
                .any(|item| item.path == "readme.md" && item.staged)
        );

        let conflict = GitMergeResult {
            status: GitMergeStatus::Conflict,
            files: 1,
            additions: 1,
            deletions: 1,
            conflicts: vec!["readme.md".into()],
            message: Some("parche no aplicable".into()),
        };
        let text = merge_result_text(&conflict);
        assert!(text.contains("Conflicto"));
        assert!(text.contains("readme.md"));
        assert!(text.contains("parche no aplicable"));
        assert_eq!(
            merge_result_text(&GitMergeResult {
                status: GitMergeStatus::Empty,
                files: 0,
                additions: 0,
                deletions: 0,
                conflicts: Vec::new(),
                message: None,
            }),
            "El worktree de origen no tiene cambios para fusionar."
        );

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parsea_el_diff_para_slint() {
        let lines = parse_patch(
            "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1,2 +1,2 @@\n uno\n-dos\n+DOS\n",
        );
        let items: Vec<DiffLineItem> = lines.iter().map(diff_line_item).collect();
        assert_eq!(items[0].kind, "meta");
        assert_eq!(items[3].kind, "hunk");
        assert_eq!(items[4].kind, "context");
        assert_eq!(items[4].prefix, " ");
        assert_eq!(items[4].line, "1:1");
        assert_eq!(items[5].kind, "delete");
        assert_eq!(items[5].prefix, "-");
        assert_eq!(items[5].line, "2");
        assert_eq!(items[6].kind, "add");
        assert_eq!(items[6].prefix, "+");
        assert_eq!(items[6].line, "2");
    }

    #[test]
    fn formatea_gh_pr_checks_y_borrador() {
        let gh = domain_gh_status(ModelGhStatus {
            installed: true,
            authenticated: true,
            version: Some("gh version 2.60.0".into()),
            message: None,
            docs_url: "https://cli.github.com/".into(),
        });
        assert!(gh_status_text(&gh).contains("sesión iniciada"));
        let missing = domain_gh_status(ModelGhStatus {
            installed: false,
            authenticated: false,
            version: None,
            message: Some("gh no está instalado".into()),
            docs_url: "https://cli.github.com/".into(),
        });
        assert_eq!(gh_status_text(&missing), "gh no está instalado");

        assert_eq!(pr_text(None), "La rama actual no tiene pull request.");
        let pr = PullRequestInfo {
            number: 12,
            title: "Flujo git".into(),
            state: "OPEN".into(),
            url: "https://github.com/acme/app/pull/12".into(),
            is_draft: true,
            base_branch: "main".into(),
            head_branch: "feat/x".into(),
            review_decision: Some("CHANGES_REQUESTED".into()),
            reviews: Vec::new(),
            comments: Vec::new(),
        };
        let text = pr_text(Some(&pr));
        assert!(text.contains("PR #12"));
        assert!(text.contains("abierta"));
        assert!(text.contains("borrador"));
        assert!(text.contains("CHANGES_REQUESTED"));

        let checks = vec![
            PullRequestCheck {
                name: "tests".into(),
                state: "SUCCESS".into(),
                bucket: "passed".into(),
                url: Some("https://ci/1".into()),
                workflow: Some("CI".into()),
            },
            PullRequestCheck {
                name: "lint".into(),
                state: "FAILURE".into(),
                bucket: "failed".into(),
                url: None,
                workflow: None,
            },
        ];
        assert_eq!(
            checks_summary_text(&checks),
            "Checks: 1 ok · 1 fallo(s) · 0 pendiente(s) · 2 total"
        );
        let items: Vec<PullRequestCheckItem> = checks.iter().map(check_item).collect();
        assert_eq!(items[0].detail, "CI · SUCCESS");
        assert_eq!(items[1].detail, "FAILURE");
        assert_eq!(items[0].url, "https://ci/1");

        let root = temp_dir("draft");
        let repo = root.join("repo");
        init_repo(&repo);
        add_origin_with_main(&repo, &root);
        run_git(&repo, &["switch", "-q", "-c", "feat/pr"]);
        fs::write(repo.join("nuevo.txt"), "contenido\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-q", "-m", "feat: añade archivo"]);
        let state = state_with_workspace(&root, "w1", &repo);
        let draft = draft_pr(&state, "w1").unwrap();
        assert_eq!(draft.title, "feat: añade archivo");
        assert!(draft.body.contains("feat: añade archivo"));
        assert!(draft.body.contains("feat/pr"));
        assert_eq!(draft.base, "main");
        assert_eq!(draft.head, "feat/pr");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn workspace_inexistente_o_sin_carpeta_falla() {
        let root = temp_dir("missing");
        let state = state_with_workspace(&root, "w1", &root.join("no-existe"));
        assert!(refresh_changes(&state, "nope").unwrap_err().contains("no existe"));
        let error = refresh_changes(&state, "w1").unwrap_err();
        assert!(error.contains("no es una carpeta") || error.contains("no existe"), "{error}");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
