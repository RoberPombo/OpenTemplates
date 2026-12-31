//! Reglas del wizard de creación de workspaces, portadas de
//! `OpenConfApp/src/domain/workspace/wizard.ts`.
//!
//! Identificadores, derivados, conflictos de checkout principal y validación
//! por paso.

pub use crate::core::domain::shared::paths::slugify;
use crate::core::model::{Workspace, WorkspaceMode};

pub fn default_branch(slug: &str) -> String {
    if slug.is_empty() {
        "rama".into()
    } else {
        slug.into()
    }
}

pub fn default_worktree_path(worktrees_root: &str, repo_name: &str, slug: &str) -> String {
    let root = worktrees_root.strip_suffix('/').unwrap_or(worktrees_root);
    let repo = slugify(repo_name);
    let workspace = if slug.is_empty() { "workspace" } else { slug };
    format!("{root}/{repo}/{workspace}")
}

/// Workspaces en checkout principal del mismo repo (aviso de colisión).
pub fn principal_conflicts<'a>(workspaces: &'a [Workspace], repo_id: &str) -> Vec<&'a Workspace> {
    workspaces
        .iter()
        .filter(|workspace| {
            workspace.repo_id.as_deref() == Some(repo_id)
                && workspace.mode == WorkspaceMode::Principal
        })
        .collect()
}

/// Workspaces en checkout principal sobre la misma ruta.
pub fn path_conflicts<'a>(workspaces: &'a [Workspace], repo_path: &str) -> Vec<&'a Workspace> {
    workspaces
        .iter()
        .filter(|workspace| {
            workspace.mode == WorkspaceMode::Principal && workspace.project_path == repo_path
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardMode {
    Principal,
    Worktree,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardStepInput {
    pub loose: bool,
    pub loose_path: String,
    pub repo_id: Option<String>,
    pub name: String,
    pub mode: WizardMode,
    pub use_existing: bool,
    pub branch: String,
}

pub fn can_continue(step: i32, input: &WizardStepInput) -> bool {
    match step {
        0 => {
            if input.loose {
                !input.loose_path.trim().is_empty()
            } else {
                input.repo_id.is_some()
            }
        }
        2 => {
            if input.name.trim().is_empty() {
                return false;
            }
            if !input.loose
                && input.mode == WizardMode::Worktree
                && input.use_existing
                && input.branch.trim().is_empty()
            {
                return false;
            }
            true
        }
        _ => true,
    }
}

pub fn quick_profile_id(name: &str, existing_ids: &[String]) -> Result<String, String> {
    if name.trim().is_empty() {
        return Err("Ponle un nombre al perfil.".into());
    }
    let id = slugify(name);
    if id.is_empty() {
        return Err("El nombre del perfil no genera un identificador válido.".into());
    }
    if existing_ids.iter().any(|existing| existing == &id) {
        return Err(format!("Ya existe un perfil con el id \"{id}\"."));
    }
    Ok(id)
}

pub fn workspace_name_error(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        Some("Ponle un nombre al workspace.".into())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    fn workspace(
        id: &str,
        repo_id: Option<&str>,
        mode: WorkspaceMode,
        project_path: &str,
    ) -> Workspace {
        Workspace {
            id: id.into(),
            name: id.into(),
            repo_id: repo_id.map(str::to_string),
            project_path: project_path.into(),
            mode,
            ..Default::default()
        }
    }

    #[test]
    fn slugify_normaliza() {
        assert_eq!(slugify("Mi Workspace"), "mi-workspace");
        assert_eq!(slugify("  Hola!! Mundo??  "), "hola-mundo");
        assert_eq!(slugify("A/B_C"), "a-b-c");
        assert_eq!(slugify("Canción"), "cancion");
        assert_eq!(slugify("Árbol raro ✓"), "arbol-raro");
        assert_eq!(slugify(""), "");
        assert_eq!(slugify("!!!"), "");
    }

    #[test]
    fn derivados_del_wizard() {
        assert_eq!(default_branch("mi-rama"), "mi-rama");
        assert_eq!(default_branch(""), "rama");
        assert_eq!(
            default_worktree_path("/data/worktrees/", "Mi Repo", "feature"),
            "/data/worktrees/mi-repo/feature"
        );
        assert_eq!(
            default_worktree_path("/data/worktrees", "Repo", ""),
            "/data/worktrees/repo/workspace"
        );
    }

    #[test]
    fn conflictos_de_checkout_principal() {
        let principal = workspace("w1", Some("r1"), WorkspaceMode::Principal, "/repo");
        let worktree = workspace("w2", Some("r1"), WorkspaceMode::Worktree, "/wt");
        let other_repo = workspace("w3", Some("r2"), WorkspaceMode::Principal, "/repo2");
        let loose = workspace("w4", None, WorkspaceMode::Principal, "/repo");
        let all = [principal, worktree, other_repo, loose];

        let conflicts: Vec<&str> = principal_conflicts(&all, "r1")
            .iter()
            .map(|w| w.id.as_str())
            .collect();
        assert_eq!(conflicts, vec!["w1"]);
        assert!(principal_conflicts(&all[1..2], "r1").is_empty());

        let path_matches: Vec<&str> = path_conflicts(&all, "/repo")
            .iter()
            .map(|w| w.id.as_str())
            .collect();
        assert_eq!(path_matches, vec!["w1", "w4"]);
        assert!(path_conflicts(&all[1..2], "/repo").is_empty());
    }

    #[test]
    fn can_continue_por_pasos() {
        let base = WizardStepInput {
            loose: false,
            loose_path: String::new(),
            repo_id: Some("r1".into()),
            name: String::new(),
            mode: WizardMode::Worktree,
            use_existing: false,
            branch: String::new(),
        };

        assert!(can_continue(0, &base));
        assert!(!can_continue(
            0,
            &WizardStepInput {
                repo_id: None,
                ..base.clone()
            }
        ));
        assert!(!can_continue(
            0,
            &WizardStepInput {
                loose: true,
                loose_path: "  ".into(),
                ..base.clone()
            }
        ));
        assert!(can_continue(
            0,
            &WizardStepInput {
                loose: true,
                loose_path: "/carpeta".into(),
                ..base.clone()
            }
        ));

        assert!(can_continue(1, &base));
        assert!(can_continue(3, &base));

        assert!(!can_continue(2, &base));
        assert!(!can_continue(
            2,
            &WizardStepInput {
                name: "  ".into(),
                ..base.clone()
            }
        ));
        assert!(can_continue(
            2,
            &WizardStepInput {
                name: "ws".into(),
                ..base.clone()
            }
        ));
        assert!(!can_continue(
            2,
            &WizardStepInput {
                name: "ws".into(),
                use_existing: true,
                ..base.clone()
            }
        ));
        assert!(can_continue(
            2,
            &WizardStepInput {
                name: "ws".into(),
                use_existing: true,
                branch: "dev".into(),
                ..base.clone()
            }
        ));
        assert!(can_continue(
            2,
            &WizardStepInput {
                name: "ws".into(),
                use_existing: true,
                mode: WizardMode::Principal,
                ..base.clone()
            }
        ));
        assert!(can_continue(
            2,
            &WizardStepInput {
                name: "ws".into(),
                use_existing: true,
                loose: true,
                ..base
            }
        ));
    }

    #[test]
    fn quick_profile_id_valida_nombre_slug_y_colisiones() {
        assert_eq!(
            quick_profile_id("   ", &[]),
            Err("Ponle un nombre al perfil.".into())
        );
        assert_eq!(
            quick_profile_id("!!!", &[]),
            Err("El nombre del perfil no genera un identificador válido.".into())
        );
        assert_eq!(
            quick_profile_id("Mi Profile", &strings(&["mi-profile"])),
            Err("Ya existe un perfil con el id \"mi-profile\".".into())
        );
        assert_eq!(quick_profile_id("Mi Profile", &[]), Ok("mi-profile".into()));
    }

    #[test]
    fn workspace_name_error_valida_vacio() {
        assert_eq!(
            workspace_name_error(""),
            Some("Ponle un nombre al workspace.".into())
        );
        assert_eq!(
            workspace_name_error("   "),
            Some("Ponle un nombre al workspace.".into())
        );
        assert_eq!(workspace_name_error("ws"), None);
    }
}
