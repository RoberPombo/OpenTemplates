//! Etiquetas de modo del workspace, portadas de
//! `OpenConfApp/src/domain/workspace/labels.ts`.

use crate::core::model::WorkspaceMode;

/// Etiqueta visible del modo de workspace, compartida por barra lateral y
/// cabecera.
pub fn workspace_mode_label(mode: WorkspaceMode) -> &'static str {
    match mode {
        WorkspaceMode::Adhoc => "ad-hoc",
        WorkspaceMode::Principal => "checkout principal",
        WorkspaceMode::Worktree => "worktree",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etiquetas_de_modo() {
        assert_eq!(workspace_mode_label(WorkspaceMode::Adhoc), "ad-hoc");
        assert_eq!(
            workspace_mode_label(WorkspaceMode::Principal),
            "checkout principal"
        );
        assert_eq!(workspace_mode_label(WorkspaceMode::Worktree), "worktree");
    }
}
