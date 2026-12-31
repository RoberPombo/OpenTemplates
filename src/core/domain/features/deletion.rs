//! Borrado de una feature: decisiones puras que la UI necesita antes de
//! confirmar. Portado de `OpenConfApp/src/domain/features/deletion.ts`.

use crate::core::model::{FeatureDeleteEntry, FeatureDeleteOutcome, FeatureDeletePreview};

pub use crate::core::model::FeatureDeleteSkip;

pub fn dirty_worktrees(preview: &FeatureDeletePreview) -> Vec<&FeatureDeleteEntry> {
    preview.worktrees.iter().filter(|entry| entry.dirty).collect()
}

pub fn needs_dirty_confirmation(preview: &FeatureDeletePreview) -> bool {
    !dirty_worktrees(preview).is_empty()
}

/// El botón de confirmar solo se habilita si no hay sucios o se aceptó perderlos.
pub fn can_confirm_deletion(preview: &FeatureDeletePreview, force_dirty: bool) -> bool {
    !needs_dirty_confirmation(preview) || force_dirty
}

pub fn branch_status_label(entry: &FeatureDeleteEntry) -> String {
    if !entry.branch_exists {
        return "no existe".into();
    }
    if let Some(reason) = entry.protect_reason.as_deref().filter(|reason| !reason.is_empty()) {
        return format!("se conserva: {reason}");
    }
    "se borra".into()
}

pub fn deletion_notice(outcome: &FeatureDeleteOutcome) -> String {
    let mut parts = vec![format!(
        "Feature eliminada · {} worktree(s) y {} rama(s)",
        outcome.removed_worktrees.len(),
        outcome.removed_branches.len()
    )];
    if !outcome.kept_branches.is_empty() {
        parts.push(format!(
            "{} rama(s) conservadas",
            outcome.kept_branches.len()
        ));
    }
    format!("{}.", parts.join(" · "))
}

pub fn deletion_error(outcome: &FeatureDeleteOutcome) -> String {
    let errors = if outcome.errors.is_empty() {
        "No se pudo completar.".to_string()
    } else {
        outcome.errors.join(" ")
    };
    format!("{errors} La feature sigue en la lista para poder reintentar.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> FeatureDeleteEntry {
        FeatureDeleteEntry {
            role: "root".into(),
            name: "Meta".into(),
            repo_path: "/repos/meta".into(),
            path: "/data/features/feat-1/meta".into(),
            branch: "feature/demo".into(),
            base_branch: "main".into(),
            exists: true,
            dirty: false,
            branch_exists: true,
            branch_published: false,
            branch_in_use: None,
            protect_reason: None,
        }
    }

    fn preview(worktrees: Vec<FeatureDeleteEntry>) -> FeatureDeletePreview {
        FeatureDeletePreview {
            feature_id: "feat-1".into(),
            name: "Demo".into(),
            directory: "/data/features/feat-1".into(),
            worktrees,
            warnings: Vec::new(),
        }
    }

    #[test]
    fn detects_dirty_worktrees_and_blocks_until_accepted() {
        let dirty = preview(vec![
            FeatureDeleteEntry {
                dirty: true,
                ..entry()
            },
            FeatureDeleteEntry {
                path: "/otro".into(),
                ..entry()
            },
        ]);
        assert_eq!(dirty_worktrees(&dirty).len(), 1);
        assert!(needs_dirty_confirmation(&dirty));
        assert!(!can_confirm_deletion(&dirty, false));
        assert!(can_confirm_deletion(&dirty, true));
        assert!(can_confirm_deletion(&preview(vec![entry()]), false));
    }

    #[test]
    fn labels_branches_deleted_protected_and_missing() {
        assert_eq!(branch_status_label(&entry()), "se borra");
        assert_eq!(
            branch_status_label(&FeatureDeleteEntry {
                protect_reason: Some("rama base".into()),
                ..entry()
            }),
            "se conserva: rama base"
        );
        assert_eq!(
            branch_status_label(&FeatureDeleteEntry {
                branch_exists: false,
                ..entry()
            }),
            "no existe"
        );
        assert_eq!(
            branch_status_label(&FeatureDeleteEntry {
                protect_reason: Some(String::new()),
                ..entry()
            }),
            "se borra"
        );
    }

    #[test]
    fn summarizes_outcome_and_explains_partial_failure() {
        let notice = deletion_notice(&FeatureDeleteOutcome {
            feature_deleted: true,
            removed_worktrees: vec!["/a".into(), "/b".into()],
            removed_branches: vec!["feature/demo".into()],
            kept_branches: vec![FeatureDeleteSkip {
                repo_path: "/r".into(),
                branch: "feature/demo".into(),
                reason: "publicada en origin".into(),
            }],
            errors: Vec::new(),
            warnings: Vec::new(),
        });
        assert_eq!(
            notice,
            "Feature eliminada · 2 worktree(s) y 1 rama(s) · 1 rama(s) conservadas."
        );

        let error = deletion_error(&FeatureDeleteOutcome {
            feature_deleted: false,
            removed_worktrees: vec!["/a".into()],
            removed_branches: Vec::new(),
            kept_branches: Vec::new(),
            errors: vec!["No se pudo quitar /b".into()],
            warnings: Vec::new(),
        });
        assert!(error.contains("No se pudo quitar /b"));
        assert!(error.contains("sigue en la lista"));

        let fallback = deletion_error(&FeatureDeleteOutcome {
            feature_deleted: false,
            removed_worktrees: Vec::new(),
            removed_branches: Vec::new(),
            kept_branches: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
        });
        assert_eq!(
            fallback,
            "No se pudo completar. La feature sigue en la lista para poder reintentar."
        );

        let plain = deletion_notice(&FeatureDeleteOutcome {
            feature_deleted: true,
            removed_worktrees: Vec::new(),
            removed_branches: Vec::new(),
            kept_branches: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
        });
        assert_eq!(plain, "Feature eliminada · 0 worktree(s) y 0 rama(s).");
    }
}
