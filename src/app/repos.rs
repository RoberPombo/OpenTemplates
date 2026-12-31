//! Operaciones de repositorios desde la UI: alta, listado, perfil y borrado.
//! Cada cambio vuelve a cargar el bootstrap para refrescar listas y avisos.

use crate::core::commands::{library, repos};
use crate::core::model::{Bootstrap, Repo};
use crate::core::state::AppState;

pub fn list_repos(state: &AppState) -> Vec<Repo> {
    repos::list_repos(state)
}

pub fn add_repo(state: &AppState, path: &str) -> Result<Bootstrap, String> {
    repos::add_repo(state, path.to_string())?;
    Ok(library::bootstrap(state))
}

pub fn remove_repo(state: &AppState, id: &str) -> Result<Bootstrap, String> {
    repos::remove_repo(state, id.to_string())?;
    Ok(library::bootstrap(state))
}

pub fn update_repo_profile(
    state: &AppState,
    id: &str,
    profile_id: Option<&str>,
) -> Result<Bootstrap, String> {
    let profile_id = profile_id
        .map(str::trim)
        .filter(|profile_id| !profile_id.is_empty())
        .map(str::to_string);
    repos::update_repo_profile(state, id.to_string(), profile_id)?;
    Ok(library::bootstrap(state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{ProfileManifest, Workspace, WorkspaceMode};
    use crate::core::store;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-repos-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn init_repo(path: &Path) {
        fs::create_dir_all(path).unwrap();
        for args in [
            vec!["init", "-q"],
            vec!["config", "user.name", "test"],
            vec!["config", "user.email", "test@example.com"],
        ] {
            let output = Command::new("git")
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
            let output = Command::new("git")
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

    fn profile(id: &str, name: &str) -> ProfileManifest {
        serde_json::from_value(serde_json::json!({ "id": id, "name": name })).unwrap()
    }

    #[test]
    fn anade_lista_rechaza_duplicado_y_repo_invalido() {
        let root = temp_dir("alta");
        let data_dir = root.join("data");
        let repo_path = root.join("proyecto");
        init_repo(&repo_path);
        let state = AppState::load(data_dir.clone());

        let bootstrap = add_repo(&state, &repo_path.to_string_lossy()).unwrap();
        assert_eq!(bootstrap.repos.len(), 1);
        assert_eq!(bootstrap.repos[0].name, "proyecto");
        assert_eq!(list_repos(&state).len(), 1);
        assert_eq!(list_repos(&state)[0].path, bootstrap.repos[0].path);
        assert_eq!(store::load_repos(&data_dir).len(), 1);

        let duplicated = add_repo(&state, &bootstrap.repos[0].path).unwrap_err();
        assert!(duplicated.contains("ya está añadida"), "{duplicated}");

        let not_repo = root.join("carpeta");
        fs::create_dir_all(&not_repo).unwrap();
        let invalid = add_repo(&state, &not_repo.to_string_lossy()).unwrap_err();
        assert!(invalid.contains("no es un repositorio git"), "{invalid}");
        assert_eq!(list_repos(&state).len(), 1);

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn quita_repo_y_bloquea_si_tiene_workspaces() {
        let root = temp_dir("baja");
        let data_dir = root.join("data");
        let repo_path = root.join("proyecto");
        init_repo(&repo_path);
        let state = AppState::load(data_dir.clone());
        let repo = add_repo(&state, &repo_path.to_string_lossy())
            .unwrap()
            .repos
            .remove(0);

        store::save_workspaces(
            &data_dir,
            &[Workspace {
                id: "w1".into(),
                name: "Principal".into(),
                repo_id: Some(repo.id.clone()),
                project_path: repo.path.clone(),
                mode: WorkspaceMode::Principal,
                ..Workspace::default()
            }],
        )
        .unwrap();
        drop(state);
        let state = AppState::load(data_dir.clone());

        let blocked = remove_repo(&state, &repo.id).unwrap_err();
        assert!(blocked.contains("tiene 1 workspace(s)"), "{blocked}");
        assert_eq!(list_repos(&state).len(), 1);

        store::save_workspaces(&data_dir, &[]).unwrap();
        drop(state);
        let state = AppState::load(data_dir.clone());
        let bootstrap = remove_repo(&state, &repo.id).unwrap();
        assert!(bootstrap.repos.is_empty());
        assert!(list_repos(&state).is_empty());
        assert!(store::load_repos(&data_dir).is_empty());

        let missing = remove_repo(&state, &repo.id).unwrap_err();
        assert!(missing.contains("no existe"), "{missing}");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asigna_y_quita_perfil_con_errores_de_repo_y_perfil() {
        let root = temp_dir("perfil");
        let data_dir = root.join("data");
        let repo_path = root.join("proyecto");
        init_repo(&repo_path);
        let state = AppState::load(data_dir.clone());
        state
            .profiles
            .lock()
            .unwrap()
            .push(profile("p1", "Backend"));
        let repo = add_repo(&state, &repo_path.to_string_lossy())
            .unwrap()
            .repos
            .remove(0);

        let assigned = update_repo_profile(&state, &repo.id, Some(" p1 ")).unwrap();
        assert_eq!(assigned.repos[0].profile_id.as_deref(), Some("p1"));
        assert_eq!(list_repos(&state)[0].profile_id.as_deref(), Some("p1"));

        let unknown = update_repo_profile(&state, &repo.id, Some("no-existe")).unwrap_err();
        assert!(unknown.contains("no existe"), "{unknown}");
        let missing_repo = update_repo_profile(&state, "no-existe", Some("p1")).unwrap_err();
        assert!(missing_repo.contains("no existe"), "{missing_repo}");
        assert_eq!(list_repos(&state)[0].profile_id.as_deref(), Some("p1"));

        let cleared = update_repo_profile(&state, &repo.id, Some("   ")).unwrap();
        assert!(cleared.repos[0].profile_id.is_none());
        assert!(list_repos(&state)[0].profile_id.is_none());

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
