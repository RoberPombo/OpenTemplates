//! Alta de workspaces adhoc desde la UI: usa el caso de uso real, refresca el
//! bootstrap y calcula el índice del workspace recién creado.

use crate::core::commands::{library, workspaces};
use crate::core::model::{Bootstrap, CreateWorkspaceInput};
use crate::core::state::AppState;

#[derive(Debug)]
pub struct CreatedWorkspace {
    pub workspace_id: String,
    pub bootstrap: Bootstrap,
    pub selected_index: i32,
}

pub fn create_adhoc_workspace(
    state: &AppState,
    name: &str,
    folder: &str,
) -> Result<CreatedWorkspace, String> {
    let input = CreateWorkspaceInput {
        name: name.trim().to_string(),
        project_path: Some(folder.trim().to_string()),
        mode: Some("adhoc".into()),
        ..CreateWorkspaceInput::default()
    };
    create_workspace_with(state, input)
}

pub fn create_repo_workspace(
    state: &AppState,
    name: &str,
    repo_id: &str,
    mode: &str,
) -> Result<CreatedWorkspace, String> {
    let input = CreateWorkspaceInput {
        name: name.trim().to_string(),
        repo_id: Some(repo_id.trim().to_string()),
        mode: Some(mode.trim().to_string()),
        ..CreateWorkspaceInput::default()
    };
    create_workspace_with(state, input)
}

fn create_workspace_with(
    state: &AppState,
    input: CreateWorkspaceInput,
) -> Result<CreatedWorkspace, String> {
    let outcome = workspaces::create_workspace(state, input)?;
    let bootstrap = library::bootstrap(state);
    let selected_index = bootstrap
        .workspaces
        .iter()
        .position(|workspace| workspace.id == outcome.workspace.id)
        .map(|index| index as i32)
        .unwrap_or(-1);
    Ok(CreatedWorkspace {
        workspace_id: outcome.workspace.id,
        bootstrap,
        selected_index,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{Workspace, WorkspaceMode};
    use crate::core::store;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-create-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rechaza_nombre_vacio_sin_crear_workspace() {
        let root = temp_dir("nombre");
        let data_dir = root.join("data");
        let project = root.join("proyecto");
        fs::create_dir_all(&project).unwrap();
        let state = AppState::load(data_dir.clone());

        let err = create_adhoc_workspace(&state, "   ", &project.to_string_lossy()).unwrap_err();

        assert_eq!(err, "El nombre del workspace no puede estar vacío");
        assert_eq!(store::load_workspaces(&data_dir).0.len(), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rechaza_carpeta_inexistente_o_que_no_es_directorio() {
        let root = temp_dir("carpeta");
        let data_dir = root.join("data");
        let file = root.join("archivo.txt");
        fs::write(&file, "no es carpeta").unwrap();
        let state = AppState::load(data_dir.clone());

        let missing = root.join("no-existe");
        let err = create_adhoc_workspace(&state, "Demo", &missing.to_string_lossy()).unwrap_err();
        assert!(err.contains("No se pudo abrir"));

        let err = create_adhoc_workspace(&state, "Demo", &file.to_string_lossy()).unwrap_err();
        assert!(err.contains("no es una carpeta"));
        assert_eq!(store::load_workspaces(&data_dir).0.len(), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn crea_workspace_adhoc_canonico_y_selecciona_el_nuevo_al_refrescar() {
        let root = temp_dir("flujo");
        let data_dir = root.join("data");
        let existente = root.join("existente");
        let proyecto = root.join("proyecto");
        let sub = proyecto.join("sub");
        fs::create_dir_all(&existente).unwrap();
        fs::create_dir_all(&sub).unwrap();
        store::save_workspaces(
            &data_dir,
            &[Workspace {
                id: "w-viejo".into(),
                name: "Viejo".into(),
                project_path: existente.to_string_lossy().to_string(),
                mode: WorkspaceMode::Adhoc,
                ..Workspace::default()
            }],
        )
        .unwrap();
        let state = AppState::load(data_dir.clone());

        // La ruta con `..` se canonicaliza antes de guardarla.
        let raw_path = sub.join("..").to_string_lossy().to_string();
        let created = create_adhoc_workspace(&state, "  Nuevo  ", &raw_path).unwrap();

        assert_eq!(created.bootstrap.workspaces.len(), 2);
        assert_eq!(created.selected_index, 1);
        let nuevo = &created.bootstrap.workspaces[1];
        assert_eq!(nuevo.id, created.workspace_id);
        assert_eq!(nuevo.name, "Nuevo");
        assert_eq!(nuevo.mode, WorkspaceMode::Adhoc);
        assert_eq!(
            nuevo.project_path,
            fs::canonicalize(&proyecto).unwrap().to_string_lossy()
        );
        assert!(!nuevo.missing);

        let persisted = store::load_workspaces(&data_dir).0;
        assert_eq!(persisted.len(), 2);
        assert!(persisted.iter().any(|ws| ws.id == created.workspace_id));
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    fn init_repo(path: &std::path::Path) {
        fs::create_dir_all(path).unwrap();
        for args in [
            vec!["init", "-q"],
            vec!["config", "user.name", "test"],
            vec!["config", "user.email", "test@example.com"],
        ] {
            let output = std::process::Command::new("git")
                .arg("-C")
                .arg(path)
                .args(args)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        fs::write(path.join("readme.md"), "hola\n").unwrap();
        for args in [vec!["add", "."], vec!["commit", "-q", "-m", "init"]] {
            let output = std::process::Command::new("git")
                .arg("-C")
                .arg(path)
                .args(args)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    fn state_with_repo(label: &str) -> (AppState, PathBuf, PathBuf, String) {
        let root = temp_dir(label);
        let data_dir = root.join("data");
        let repo_path = root.join("repo");
        init_repo(&repo_path);
        let state = AppState::load(data_dir);
        let repo =
            crate::core::commands::repos::add_repo(&state, repo_path.to_string_lossy().to_string())
                .unwrap();
        (state, root, repo_path, repo.id)
    }

    #[test]
    fn crea_workspace_principal_desde_repo() {
        let (state, root, repo_path, repo_id) = state_with_repo("principal");
        let created = create_repo_workspace(&state, "  Principal  ", &repo_id, "principal")
            .expect("workspace principal");

        assert_eq!(created.bootstrap.workspaces.len(), 1);
        assert_eq!(created.selected_index, 0);
        let workspace = &created.bootstrap.workspaces[0];
        assert_eq!(workspace.name, "Principal");
        assert_eq!(workspace.mode, WorkspaceMode::Principal);
        assert_eq!(workspace.repo_id.as_deref(), Some(repo_id.as_str()));
        assert_eq!(
            workspace.project_path,
            fs::canonicalize(&repo_path).unwrap().to_string_lossy()
        );
        assert!(workspace.branch.is_some());

        assert_eq!(store::load_workspaces(&state.data_dir).0.len(), 1);
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn crea_workspace_worktree_desde_repo() {
        let (state, root, _repo_path, repo_id) = state_with_repo("worktree");
        let created = create_repo_workspace(&state, "Feature Login", &repo_id, "worktree")
            .expect("workspace worktree");

        assert_eq!(created.bootstrap.workspaces.len(), 1);
        let workspace = &created.bootstrap.workspaces[0];
        assert_eq!(workspace.name, "Feature Login");
        assert_eq!(workspace.mode, WorkspaceMode::Worktree);
        assert_eq!(workspace.repo_id.as_deref(), Some(repo_id.as_str()));
        assert_eq!(workspace.branch.as_deref(), Some("feature-login"));
        assert!(std::path::Path::new(&workspace.project_path).is_dir());
        assert!(workspace.worktree_path.is_some());

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rechaza_modo_invalido_o_sin_repo_sin_crear_workspace() {
        let (state, root, _repo_path, repo_id) = state_with_repo("validacion");

        let err = create_repo_workspace(&state, "Demo", &repo_id, "raro").unwrap_err();
        assert!(err.contains("Modo de workspace desconocido"), "{err}");

        let err = create_repo_workspace(&state, "Demo", "", "principal").unwrap_err();
        assert!(err.contains("Elige un repositorio"), "{err}");

        let err = create_repo_workspace(&state, "Demo", "no-existe", "worktree").unwrap_err();
        assert!(err.contains("no existe"), "{err}");

        assert_eq!(state.workspaces.lock().unwrap().len(), 0);
        assert_eq!(store::load_workspaces(&state.data_dir).0.len(), 0);
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
