//! Helpers compartidos por los comandos: contextos materializados, conflictos, repos y perfiles.

use crate::core::config;
use crate::core::context;
use crate::core::git;
use crate::core::model::{ConfigOutcome, Repo, ServerInfo, Workspace, WorkspaceMode};
use crate::core::profiles;
use crate::core::runner::{self, Owner};
use crate::core::server;
use crate::core::state::AppState;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(crate) fn find_opencode_bin() -> Option<PathBuf> {
    runner::find_opencode_bin()
}

pub(crate) fn info_of(workspace_id: &str, handle: &mut server::ServerHandle) -> Option<ServerInfo> {
    runner::info_for(&Owner::Workspace(workspace_id.to_string()), handle)
}

pub(crate) fn repo_of(state: &AppState, id: &str) -> Result<Repo, String> {
    state
        .repos
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .iter()
        .find(|repo| repo.id == id)
        .cloned()
        .ok_or_else(|| format!("El repositorio '{id}' no existe"))
}

pub(crate) fn repo_from_path(path: &Path) -> Result<Repo, String> {
    let toplevel = git::toplevel(path)?;
    let remote = git::remote_url(&toplevel);
    let name = toplevel
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| toplevel.to_string_lossy().to_string());
    let now = now_ms();
    Ok(Repo {
        id: uuid::Uuid::new_v4().simple().to_string(),
        name,
        path: toplevel.to_string_lossy().to_string(),
        provider: git::provider(remote.as_deref()),
        remote,
        main_branch: git::main_branch(&toplevel),
        profile_id: None,
        bootstrap: Vec::new(),
        created_at: now,
        updated_at: now,
    })
}

pub(crate) fn materialize_workspace_in(
    data_dir: &Path,
    workspace: &Workspace,
    workspace_dir: &Path,
) -> Result<(String, config::Materialized), String> {
    let root = project_root(workspace);
    let context = runner::materialize(data_dir, workspace, workspace_dir, &root)?;
    let mut materialized = context.materialized;
    // Al pasar a un contexto por worktree cambia la huella; la DB del contexto
    // anterior se copia para no perder las sesiones vivas.
    context::migrate_db(
        data_dir,
        workspace.context_hash.as_deref(),
        &context.dir,
        &mut materialized.warnings,
    );
    // Los workspaces anteriores guardaban su DB en workspaces/<id>.
    context::migrate_legacy_db(
        &data_dir.join("workspaces").join(&workspace.id),
        &context.dir,
        &mut materialized.warnings,
    );
    Ok((context.hash, materialized))
}

pub(crate) fn materialize_workspace(
    state: &AppState,
    workspace: &Workspace,
    workspace_dir: &Path,
) -> Result<(String, config::Materialized), String> {
    materialize_workspace_in(&state.data_dir, workspace, workspace_dir)
}

/// Ejecuta una tarea síncrona pesada fuera del runtime async de Tokio.
pub(crate) async fn blocking<T, F>(label: &str, task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|error| format!("No se pudo completar {label}: {error}"))?
}

pub(crate) fn materialize_and_remember(
    state: &AppState,
    workspace: &Workspace,
    workspace_dir: &Path,
) -> Result<(Workspace, config::Materialized), String> {
    let (hash, materialized) = materialize_workspace(state, workspace, workspace_dir)?;
    let refreshed = remember_context(state, &workspace.id, &hash)?;
    Ok((refreshed, materialized))
}

/// Raíz del contexto: la carpeta del worktree, no el checkout principal. Así
/// cada worktree tiene su propio contexto y sus propias instrucciones, y varios
/// roles dentro del mismo worktree comparten el servidor.
pub(crate) fn project_root(workspace: &Workspace) -> String {
    std::fs::canonicalize(&workspace.project_path)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|_| workspace.project_path.clone())
}

/// Recuerda en el workspace la huella que acaba de materializarse.
pub(crate) fn remember_context(
    state: &AppState,
    workspace_id: &str,
    hash: &str,
) -> Result<Workspace, String> {
    let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
    let workspace = workspaces
        .iter_mut()
        .find(|workspace| workspace.id == workspace_id)
        .ok_or_else(|| format!("Workspace '{workspace_id}' no existe"))?;
    workspace.context_hash = Some(hash.to_string());
    workspace.updated_at = now_ms();
    Ok(workspace.clone())
}

pub(crate) fn outcome(workspace: Workspace, materialized: config::Materialized) -> ConfigOutcome {
    ConfigOutcome {
        workspace,
        config_path: materialized.config_path.to_string_lossy().to_string(),
        agents_path: materialized.agents_path.to_string_lossy().to_string(),
        warnings: materialized.warnings,
    }
}

pub(crate) fn conflicts(workspaces: &[Workspace], candidate: &Workspace) -> Vec<String> {
    let mut warnings = Vec::new();
    for other in workspaces {
        if other.id == candidate.id {
            continue;
        }
        if other.project_path == candidate.project_path {
            warnings.push(format!(
                "Ya hay un workspace «{}» sobre esta misma carpeta. Para trabajar en paralelo, crea un worktree.",
                other.name
            ));
            continue;
        }
        let same_repo = candidate.repo_id.is_some() && other.repo_id == candidate.repo_id;
        if same_repo
            && candidate.mode == WorkspaceMode::Principal
            && other.mode == WorkspaceMode::Principal
        {
            warnings.push(format!(
                "Ya hay un workspace «{}» sobre el checkout principal de este repositorio. Dos procesos sobre la misma carpeta comparten ficheros y estado git; usa un worktree.",
                other.name
            ));
        }
    }
    warnings
}

pub(crate) fn profile_pending_for(state: &AppState, workspace: &Workspace) -> bool {
    let Some(repo_id) = workspace.repo_id.as_deref() else {
        return false;
    };
    let repo_profile = state
        .repos
        .lock()
        .ok()
        .and_then(|repos| repos.iter().find(|repo| repo.id == repo_id).cloned())
        .and_then(|repo| repo.profile_id);
    let Some(profile_id) = repo_profile else {
        return false;
    };
    let current = state
        .profiles
        .lock()
        .ok()
        .and_then(|profiles| {
            profiles
                .iter()
                .find(|profile| profile.id == profile_id)
                .cloned()
        })
        .map(|profile| profile.version);
    let frozen = profiles::read_lock(&state.data_dir.join("workspaces").join(&workspace.id));
    if let Some(lock) = &frozen
        && lock.profile_id.as_deref() != Some(profile_id.as_str())
    {
        return true;
    }
    let frozen = frozen.map(|lock| {
        lock.repo_profile_revision
            .or(lock.profile_version)
            .unwrap_or(0)
    });
    match (current, frozen) {
        (Some(current), Some(frozen)) => current > frozen,
        _ => false,
    }
}
