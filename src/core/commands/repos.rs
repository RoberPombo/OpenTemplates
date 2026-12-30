//! Comandos de repositorios: alta, refresco, perfil congelado y borrado.

use super::common::{now_ms, repo_from_path, repo_of};
use crate::core::git;
use crate::core::model::Repo;
use crate::core::state::{AppState, expand_tilde};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Repos
// ---------------------------------------------------------------------------

pub fn list_repos(state: &AppState) -> Vec<Repo> {
    state
        .repos
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default()
}

pub fn add_repo(state: &AppState, path: String) -> Result<Repo, String> {
    let repo = repo_from_path(&expand_tilde(path.trim()))?;
    {
        let repos = state.repos.lock().map_err(|_| "estado bloqueado")?;
        if let Some(existing) = repos.iter().find(|item| item.path == repo.path) {
            return Err(format!(
                "Esa carpeta ya está añadida como repositorio «{}».",
                existing.name
            ));
        }
    }
    state
        .repos
        .lock()
        .map_err(|_| "estado bloqueado")?
        .push(repo.clone());
    state.save_repos()?;
    Ok(repo)
}

/// Candidatos de configuración ignorada del checkout de un repo registrado.
/// Solo devuelve rutas y tipo; nunca contenido.
pub fn detect_bootstrap_candidates(
    state: &AppState,
    repo_id: String,
) -> Result<crate::core::bootstrap_candidates::BootstrapDetection, String> {
    let repo = repo_of(&state, &repo_id)?;
    crate::core::bootstrap_candidates::detect(Path::new(&repo.path))
}

pub fn refresh_repo(state: &AppState, id: String) -> Result<Repo, String> {
    let mut repos = state.repos.lock().map_err(|_| "estado bloqueado")?;
    let index = repos
        .iter()
        .position(|repo| repo.id == id)
        .ok_or_else(|| format!("El repositorio '{id}' no existe"))?;
    let path = PathBuf::from(&repos[index].path);
    let remote = git::remote_url(&path);
    repos[index].remote = remote.clone();
    repos[index].provider = git::provider(remote.as_deref());
    repos[index].main_branch = git::main_branch(&path);
    repos[index].updated_at = now_ms();
    let repo = repos[index].clone();
    drop(repos);
    state.save_repos()?;
    Ok(repo)
}

pub fn update_repo_profile(
    state: &AppState,
    id: String,
    profile_id: Option<String>,
) -> Result<Repo, String> {
    let profile_id = profile_id.filter(|id| !id.trim().is_empty());
    if let Some(profile_id) = &profile_id {
        let exists = state
            .profiles
            .lock()
            .map_err(|_| "estado bloqueado")?
            .iter()
            .any(|profile| profile.id == *profile_id);
        if !exists {
            return Err(format!("El perfil '{profile_id}' no existe"));
        }
    }
    let mut repos = state.repos.lock().map_err(|_| "estado bloqueado")?;
    let repo = repos
        .iter_mut()
        .find(|repo| repo.id == id)
        .ok_or_else(|| format!("El repositorio '{id}' no existe"))?;
    repo.profile_id = profile_id;
    repo.updated_at = now_ms();
    let repo = repo.clone();
    drop(repos);
    state.save_repos()?;
    Ok(repo)
}

pub fn remove_repo(state: &AppState, id: String) -> Result<(), String> {
    {
        let workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        let count = workspaces
            .iter()
            .filter(|workspace| workspace.repo_id.as_deref() == Some(id.as_str()))
            .count();
        if count > 0 {
            return Err(format!(
                "No se puede quitar el repositorio: tiene {count} workspace(s). Elimínalos primero."
            ));
        }
    }
    {
        let mut repos = state.repos.lock().map_err(|_| "estado bloqueado")?;
        let before = repos.len();
        repos.retain(|repo| repo.id != id);
        if repos.len() == before {
            return Err(format!("El repositorio '{id}' no existe"));
        }
    }
    state.save_repos()
}
