//! Mapeo del bootstrap y del estado del núcleo a los modelos que consume Slint.

use std::collections::HashSet;

use crate::core::model::{Bootstrap, ProfileManifest, Repo, Workspace, WorkspaceMode};
use crate::{RepoItem, WorkspaceItem};

fn mode_label(mode: WorkspaceMode) -> &'static str {
    match mode {
        WorkspaceMode::Adhoc => "ad-hoc",
        WorkspaceMode::Principal => "checkout principal",
        WorkspaceMode::Worktree => "worktree",
    }
}

pub fn workspace_item(workspace: &Workspace, running: &HashSet<&str>) -> WorkspaceItem {
    let active = running.contains(workspace.id.as_str());
    let mut segments = vec![mode_label(workspace.mode).to_string()];
    if let Some(branch) = workspace
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|branch| !branch.is_empty())
    {
        segments.push(branch.to_string());
    }
    let state = if workspace.missing {
        "carpeta no encontrada"
    } else if active {
        "activo"
    } else if workspace.profile_pending {
        "perfil pendiente"
    } else {
        "parado"
    };
    segments.push(state.to_string());
    WorkspaceItem {
        name: workspace.name.as_str().into(),
        detail: segments.join(" · ").into(),
        active,
    }
}

pub fn workspace_items(bootstrap: &Bootstrap) -> Vec<WorkspaceItem> {
    let running: HashSet<&str> = bootstrap
        .running
        .iter()
        .map(|server| server.workspace_id.as_str())
        .collect();
    bootstrap
        .workspaces
        .iter()
        .map(|workspace| workspace_item(workspace, &running))
        .collect()
}

pub fn repo_item(repo: &Repo, profiles: &[ProfileManifest]) -> RepoItem {
    let profile = repo
        .profile_id
        .as_deref()
        .map(|id| {
            profiles
                .iter()
                .find(|profile| profile.id == id)
                .map(|profile| profile.name.as_str())
                .unwrap_or(id)
        })
        .unwrap_or("sin perfil");
    RepoItem {
        id: repo.id.as_str().into(),
        name: repo.name.as_str().into(),
        detail: format!("{} · perfil: {}", repo.path, profile).into(),
        profile: profile.into(),
    }
}

pub fn repo_items(bootstrap: &Bootstrap) -> Vec<RepoItem> {
    bootstrap
        .repos
        .iter()
        .map(|repo| repo_item(repo, &bootstrap.profiles))
        .collect()
}

/// Mantiene el índice seleccionado si sigue siendo válido; si no, elige el
/// primero disponible (o ninguno si la lista está vacía).
pub fn resolve_selection(current: i32, len: usize) -> i32 {
    if len == 0 {
        -1
    } else if current >= 0 && (current as usize) < len {
        current
    } else {
        0
    }
}
