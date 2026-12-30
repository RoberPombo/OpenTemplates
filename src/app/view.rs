//! Mapeo del bootstrap y del estado del núcleo a los modelos que consume Slint.

use std::collections::HashSet;

use crate::WorkspaceItem;
use crate::core::model::{Bootstrap, Workspace, WorkspaceMode};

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
