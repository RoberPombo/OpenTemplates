//! Comandos de workspaces: alta, edición, perfil y borrado.

use super::common::{
    blocking, conflicts, materialize_and_remember, materialize_workspace, materialize_workspace_in,
    now_ms, outcome, remember_context, repo_of,
};
use super::lifecycle::start_workspace;
use crate::config;
use crate::context;
use crate::git;
use crate::model::{ConfigOutcome, CreateWorkspaceInput, Repo, SkillRef, Workspace, WorkspaceMode};
use crate::profiles;
use crate::runner::{self, Owner};
use crate::server;
use crate::state::{AppState, ensure_workspace_dir, expand_tilde};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::State;

// ---------------------------------------------------------------------------
// Workspaces
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn create_workspace(
    state: State<'_, AppState>,
    input: CreateWorkspaceInput,
) -> Result<ConfigOutcome, String> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("El nombre del workspace no puede estar vacío".into());
    }
    let mode = match input.mode.as_deref().unwrap_or("adhoc") {
        "principal" => WorkspaceMode::Principal,
        "worktree" => WorkspaceMode::Worktree,
        "adhoc" | "" => WorkspaceMode::Adhoc,
        other => return Err(format!("Modo de workspace desconocido: '{other}'")),
    };

    let repo = match input.repo_id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => Some(repo_of(&state, id)?),
        None => None,
    };
    if mode != WorkspaceMode::Adhoc && repo.is_none() {
        return Err("Elige un repositorio para este workspace".into());
    }

    let mut warnings: Vec<String> = Vec::new();
    let profiles_root = state.profiles_root();
    // El perfil ya no se elige por sesión: manda el del repo. En carpetas
    // sueltas o repos sin perfil se acepta el del alta como semilla.
    let requested_profile_id = repo
        .as_ref()
        .and_then(|repo| repo.profile_id.clone())
        .or_else(|| input.profile_id.clone())
        .filter(|id| !id.is_empty());
    if let (Some(repo), Some(profile_id)) = (&repo, &requested_profile_id)
        && repo.profile_id.is_none()
    {
        let mut repos = state.repos.lock().map_err(|_| "estado bloqueado")?;
        if let Some(stored) = repos.iter_mut().find(|item| item.id == repo.id) {
            stored.profile_id = Some(profile_id.clone());
            stored.updated_at = now_ms();
        }
    }
    let manifest = match requested_profile_id.as_deref() {
        Some(id) => Some(
            state
                .profiles
                .lock()
                .map_err(|_| "estado bloqueado")?
                .iter()
                .find(|template| template.id == id)
                .cloned()
                .ok_or_else(|| format!("El perfil '{id}' no existe"))?,
        ),
        None => None,
    };

    let mut branch = input
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let mut worktree_path: Option<PathBuf> = None;
    // Base real con la que se crea el worktree; se guarda para poder repararlo.
    let mut base_branch: Option<String> = None;
    let project_path: PathBuf;

    match mode {
        WorkspaceMode::Principal => {
            let repo = repo.as_ref().expect("repo validado");
            project_path = PathBuf::from(&repo.path);
            branch = branch.or_else(|| git::current_branch(&project_path));
        }
        WorkspaceMode::Worktree => {
            let repo = repo.as_ref().expect("repo validado");
            let slug = git::slugify(&name);
            let default_branch = match &input.issue {
                Some(issue) => format!("{}-{}", issue.number, slug),
                None => slug.clone(),
            };
            let branch_name = branch.clone().unwrap_or(default_branch);
            let worktrees_root = state.worktrees_root();
            let default_path = worktrees_root.join(git::slugify(&repo.name)).join(&slug);
            let path = match input
                .worktree_path
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                Some(raw) => {
                    let raw = expand_tilde(raw);
                    if raw.is_absolute() {
                        raw
                    } else {
                        worktrees_root.join(raw)
                    }
                }
                None => default_path,
            };
            if path.exists() {
                return Err(format!(
                    "La ruta '{}' ya existe. Elige otra para el worktree.",
                    path.display()
                ));
            }
            if input.fetch {
                git::fetch(&PathBuf::from(&repo.path))?;
            }
            let branch_exists = git::local_branch_exists(&PathBuf::from(&repo.path), &branch_name);
            if input.use_existing_branch {
                if !branch_exists {
                    return Err(format!("La rama '{branch_name}' no existe en el repo."));
                }
            } else if branch_exists {
                return Err(format!(
                    "La rama '{branch_name}' ya existe. Cambia el nombre del workspace o marca «usar la rama existente»."
                ));
            }
            let repo_path = PathBuf::from(&repo.path);
            let base = match input
                .base
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                Some(base) => base.to_string(),
                None => {
                    if git::remote_url(&repo_path).is_some()
                        && git::remote_branch_exists(&repo_path, &repo.main_branch)
                    {
                        format!("origin/{}", repo.main_branch)
                    } else {
                        repo.main_branch.clone()
                    }
                }
            };
            git::worktree_add(
                &repo_path,
                &path,
                &branch_name,
                &base,
                input.use_existing_branch,
            )?;
            warnings.push(format!(
                "Worktree creado en {} (rama '{branch_name}', base '{base}').",
                path.display()
            ));
            worktree_path = Some(path.clone());
            project_path = path;
            branch = Some(branch_name);
            base_branch = Some(base);
        }
        WorkspaceMode::Adhoc => {
            let raw = input
                .project_path
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("Elige la carpeta del proyecto")?;
            let project = fs::canonicalize(expand_tilde(raw))
                .map_err(|e| format!("No se pudo abrir '{raw}': {e}"))?;
            if !project.is_dir() {
                return Err(format!("'{}' no es una carpeta", project.display()));
            }
            project_path = project;
        }
    }

    let id = uuid::Uuid::new_v4().simple().to_string();
    let now = now_ms();
    let mut workspace = Workspace {
        id: id.clone(),
        name,
        repo_id: repo.as_ref().map(|repo| repo.id.clone()),
        project_path: project_path.to_string_lossy().to_string(),
        mode,
        branch,
        worktree_path: worktree_path
            .as_ref()
            .map(|path| path.to_string_lossy().to_string()),
        profile_id: manifest.as_ref().map(|manifest| manifest.id.clone()),
        profile_version: None,
        issue: input.issue.clone(),
        mcp_names: input.mcp_names.clone(),
        disabled_mcps: Vec::new(),
        skills: input.skills.clone(),
        disabled_skills: Vec::new(),
        agents: Vec::new(),
        commands: Vec::new(),
        plugins: Vec::new(),
        model: input.model.clone().filter(|model| !model.trim().is_empty()),
        models: Vec::new(),
        base_branch,
        experimental_todo: false,
        experimental_full_codemode: false,
        experimental_session_asset: false,
        context_hash: None,
        created_at: now,
        updated_at: now,
        missing: false,
        profile_pending: false,
    };

    let workspace_dir = ensure_workspace_dir(&state.data_dir, &id);
    let lock = if let Some(manifest) = &manifest {
        match profiles::freeze(manifest, &profiles_root) {
            Ok((lock, freeze_warnings)) => {
                warnings.extend(freeze_warnings);
                workspace.profile_version = Some(manifest.version);
                workspace.mcp_names = manifest.mcps.clone();
                workspace.skills = lock.skills.clone();
                workspace.agents = lock.agents.clone();
                workspace.commands = lock.commands.clone();
                workspace.plugins = lock.plugins.clone();
                workspace.model = lock.model.clone();
                workspace.models = lock.models.clone();
                Some(lock)
            }
            Err(err) => {
                rollback_worktree(&repo, &worktree_path);
                return Err(err);
            }
        }
    } else {
        None
    };
    if let Some(lock) = &lock
        && let Err(err) = profiles::write_lock(&workspace_dir, lock)
    {
        rollback_worktree(&repo, &worktree_path);
        return Err(err);
    }

    {
        let workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        warnings.extend(conflicts(&workspaces, &workspace));
    }

    let (hash, materialized) = match materialize_workspace(&state, &workspace, &workspace_dir) {
        Ok(materialized) => materialized,
        Err(err) => {
            rollback_worktree(&repo, &worktree_path);
            return Err(err);
        }
    };
    workspace.context_hash = Some(hash);
    let mut outcome = outcome(workspace.clone(), materialized);
    warnings.append(&mut outcome.warnings);
    outcome.warnings = warnings;

    state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado")?
        .push(workspace);
    state.save()?;

    Ok(outcome)
}

pub(crate) fn rollback_worktree(repo: &Option<Repo>, worktree_path: &Option<PathBuf>) {
    if let (Some(repo), Some(path)) = (repo, worktree_path) {
        let _ = git::worktree_remove(&PathBuf::from(&repo.path), path, true);
        git::worktree_prune(&PathBuf::from(&repo.path));
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn update_workspace(
    state: State<'_, AppState>,
    id: String,
    mcp_names: Vec<String>,
    skills: Vec<SkillRef>,
    model: Option<String>,
    experimental_todo: bool,
    experimental_full_codemode: bool,
    experimental_session_asset: bool,
) -> Result<ConfigOutcome, String> {
    let workspace = {
        let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        let workspace = workspaces
            .iter_mut()
            .find(|w| w.id == id)
            .ok_or_else(|| format!("Workspace '{id}' no existe"))?;
        workspace.mcp_names = mcp_names;
        workspace.skills = skills;
        workspace.model = model.filter(|m| !m.trim().is_empty());
        workspace.experimental_todo = experimental_todo;
        workspace.experimental_full_codemode = experimental_full_codemode;
        workspace.experimental_session_asset = experimental_session_asset;
        workspace
            .disabled_mcps
            .retain(|name| workspace.mcp_names.contains(name));
        workspace
            .disabled_skills
            .retain(|id| workspace.skills.iter().any(|skill| &skill.id == id));
        workspace.updated_at = now_ms();
        workspace.clone()
    };

    let workspace_dir = ensure_workspace_dir(&state.data_dir, &id);
    let mut warnings = Vec::new();

    // El lock congela la definición de los MCPs y la selección de skills.
    if let Some(mut lock) = profiles::read_lock(&workspace_dir) {
        let global = config::list_mcps();
        let (mut mcps, mcp_warnings) = profiles::resolve_mcps(
            &workspace.mcp_names,
            workspace.profile_id.as_deref(),
            &state.profiles_root(),
            &global,
        );
        // La base puede tener MCPs propios de otro perfil; si siguen
        // seleccionados, se conserva su configuración congelada.
        let mut missing = Vec::new();
        for name in &workspace.mcp_names {
            if !mcps.contains_key(name)
                && let Some(config) = lock.mcps.get(name)
            {
                missing.push((name.clone(), config.clone()));
            }
        }
        for (name, config) in missing {
            mcps.insert(name, config);
        }
        lock.mcps = mcps;
        lock.skills = workspace.skills.clone();
        lock.model = workspace.model.clone();
        warnings.extend(mcp_warnings);
        profiles::write_lock(&workspace_dir, &lock)?;
    }

    let (workspace, materialized) = materialize_and_remember(&state, &workspace, &workspace_dir)?;
    let mut outcome = outcome(workspace, materialized);
    warnings.append(&mut outcome.warnings);
    outcome.warnings = warnings;
    state.save_workspaces()?;
    Ok(outcome)
}

#[tauri::command]
pub fn set_workspace_disabled(
    state: State<'_, AppState>,
    id: String,
    disabled_mcps: Vec<String>,
    disabled_skills: Vec<String>,
) -> Result<ConfigOutcome, String> {
    let workspace = {
        let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        let workspace = workspaces
            .iter_mut()
            .find(|w| w.id == id)
            .ok_or_else(|| format!("Workspace '{id}' no existe"))?;
        workspace.disabled_mcps = disabled_mcps
            .into_iter()
            .filter(|name| workspace.mcp_names.contains(name))
            .collect();
        workspace.disabled_skills = disabled_skills
            .into_iter()
            .filter(|skill_id| workspace.skills.iter().any(|skill| &skill.id == skill_id))
            .collect();
        workspace.updated_at = now_ms();
        workspace.clone()
    };

    let workspace_dir = ensure_workspace_dir(&state.data_dir, &id);
    let (workspace, materialized) = materialize_and_remember(&state, &workspace, &workspace_dir)?;
    let outcome = outcome(workspace, materialized);
    state.save_workspaces()?;
    Ok(outcome)
}

#[tauri::command]
pub fn reapply_profile(state: State<'_, AppState>, id: String) -> Result<ConfigOutcome, String> {
    let workspace = {
        let workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        workspaces
            .iter()
            .find(|workspace| workspace.id == id)
            .cloned()
            .ok_or_else(|| format!("Workspace '{id}' no existe"))?
    };
    let profile_id = workspace
        .profile_id
        .clone()
        .ok_or("Este workspace no usa ningún perfil")?;
    let manifest = state
        .profiles
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|template| template.id == profile_id)
        .cloned()
        .ok_or_else(|| format!("El perfil '{profile_id}' ya no existe"))?;

    let workspace_dir = ensure_workspace_dir(&state.data_dir, &id);
    let (mut lock, mut warnings) = profiles::freeze(&manifest, &state.profiles_root())?;
    // Reaplicar actualiza MCPs y skills, pero conserva las instrucciones del
    // worktree y los agentes que hayan sumado otros roles. Si el worktree no
    // tiene instrucciones propias, adopta las del perfil.
    if let Some(previous) = profiles::read_lock(&workspace_dir) {
        if let Some(instructions) = previous.agents_md.filter(|text| !text.trim().is_empty()) {
            lock.agents_md = Some(instructions);
        }
        lock.subprofile_id = previous.subprofile_id;
        lock.subprofile_version = previous.subprofile_version;
        lock.subprofile_agents_md = previous.subprofile_agents_md;
        for agent in previous.agents {
            if !lock.agents.iter().any(|item| item.id == agent.id) {
                lock.agents.push(agent);
            }
        }
        for command in previous.commands {
            if !lock.commands.iter().any(|item| item.id == command.id) {
                lock.commands.push(command);
            }
        }
        for (id, filter) in previous.agent_filters {
            lock.agent_filters.entry(id).or_insert(filter);
        }
    }
    profiles::write_lock(&workspace_dir, &lock)?;

    let refreshed = {
        let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        let workspace = workspaces
            .iter_mut()
            .find(|workspace| workspace.id == id)
            .ok_or_else(|| format!("Workspace '{id}' no existe"))?;
        workspace.mcp_names = lock.mcps.keys().cloned().collect();
        workspace.skills = lock.skills.clone();
        workspace.agents = lock.agents.clone();
        workspace.commands = lock.commands.clone();
        workspace.plugins = lock.plugins.clone();
        workspace.profile_version = Some(manifest.version);
        workspace.model = lock.model.clone();
        workspace.models = lock.models.clone();
        workspace.updated_at = now_ms();
        workspace.clone()
    };

    let (refreshed, materialized) = materialize_and_remember(&state, &refreshed, &workspace_dir)?;
    let mut outcome = outcome(refreshed, materialized);
    warnings.append(&mut outcome.warnings);
    outcome.warnings = warnings;
    state.save_workspaces()?;
    Ok(outcome)
}

/// Actualiza la base congelada de un worktree a la revisión actual del perfil
/// del repo, conservando sus instrucciones propias y su subperfil. Si el
/// servidor estaba arrancado, lo reinicia con el contexto nuevo (la DB se copia
/// al materializar). No se aplica en masa: el usuario elige el worktree.
#[tauri::command]
pub async fn update_workspace_profile(
    state: State<'_, AppState>,
    id: String,
) -> Result<ConfigOutcome, String> {
    let workspace = state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|workspace| workspace.id == id)
        .cloned()
        .ok_or_else(|| format!("Workspace '{id}' no existe"))?;
    let profile_id = state
        .repos
        .lock()
        .ok()
        .and_then(|repos| {
            workspace.repo_id.as_ref().and_then(|repo_id| {
                repos
                    .iter()
                    .find(|repo| &repo.id == repo_id)
                    .and_then(|repo| repo.profile_id.clone())
            })
        })
        .or_else(|| workspace.profile_id.clone())
        .ok_or("Este workspace no tiene perfil de repo")?;
    let manifest = state
        .profiles
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|profile| profile.id == profile_id)
        .cloned()
        .ok_or_else(|| format!("El perfil '{profile_id}' ya no existe"))?;

    let workspace_dir = ensure_workspace_dir(&state.data_dir, &id);
    let profiles_root = state.profiles_root();
    let manifest_for_lock = manifest.clone();
    let workspace_dir_for_lock = workspace_dir.clone();
    let (lock, mut warnings) = blocking("preparar el perfil del workspace", move || {
        let previous = profiles::read_lock(&workspace_dir_for_lock);
        let (mut lock, warnings) = profiles::freeze(&manifest_for_lock, &profiles_root)?;
        if let Some(previous) = previous {
            lock.agents_md = previous.agents_md;
            lock.subprofile_id = previous.subprofile_id;
            lock.subprofile_version = previous.subprofile_version;
            lock.subprofile_agents_md = previous.subprofile_agents_md;
            if let Some(model) = previous.model {
                lock.model = Some(model);
            }
            lock.models = previous.models;
        }
        profiles::write_lock(&workspace_dir_for_lock, &lock)?;
        Ok((lock, warnings))
    })
    .await?;

    let refreshed = {
        let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        let workspace = workspaces
            .iter_mut()
            .find(|workspace| workspace.id == id)
            .ok_or_else(|| format!("Workspace '{id}' no existe"))?;
        workspace.profile_id = Some(manifest.id.clone());
        workspace.profile_version = Some(manifest.version);
        workspace.mcp_names = lock.mcps.keys().cloned().collect();
        workspace.skills = lock.skills.clone();
        workspace.agents = lock.agents.clone();
        workspace.commands = lock.commands.clone();
        workspace.plugins = lock.plugins.clone();
        workspace.updated_at = now_ms();
        workspace.clone()
    };

    let was_running = state
        .servers
        .lock()
        .map(|mut servers| {
            servers.values_mut().any(|handle| {
                handle.workspaces.iter().any(|workspace| workspace == &id)
                    && server::is_alive(handle)
            })
        })
        .unwrap_or(false);

    let data_dir = state.data_dir.clone();
    let workspace_for_materialize = refreshed.clone();
    let workspace_dir_for_materialize = workspace_dir.clone();
    let (hash, materialized) = blocking("materializar el workspace", move || {
        materialize_workspace_in(
            &data_dir,
            &workspace_for_materialize,
            &workspace_dir_for_materialize,
        )
    })
    .await?;
    let refreshed = remember_context(&state, &id, &hash)?;
    let mut outcome = outcome(refreshed, materialized);
    warnings.append(&mut outcome.warnings);
    outcome.warnings = warnings;
    state.save_workspaces()?;

    if was_running {
        runner::stop_owner(state.clone(), Owner::Workspace(id.clone())).await?;
        start_workspace(state, id).await?;
        outcome.warnings.push(
            "Contexto actualizado y servidor reiniciado; la DB se copió al contexto nuevo.".into(),
        );
    }
    Ok(outcome)
}

/// Capa de instrucciones del worktree: se escribe tal cual en el AGENTS.md
/// combinado de su contexto y entra en la huella.
#[tauri::command]
pub fn worktree_md(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let workspace_dir = ensure_workspace_dir(&state.data_dir, &id);
    Ok(profiles::read_lock(&workspace_dir)
        .and_then(|lock| lock.agents_md)
        .unwrap_or_default())
}

#[tauri::command]
pub fn save_worktree_md(
    state: State<'_, AppState>,
    id: String,
    content: String,
) -> Result<ConfigOutcome, String> {
    let workspace = {
        let workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        workspaces
            .iter()
            .find(|workspace| workspace.id == id)
            .cloned()
            .ok_or_else(|| format!("Workspace '{id}' no existe"))?
    };
    let workspace_dir = ensure_workspace_dir(&state.data_dir, &id);
    let mut lock = profiles::read_lock(&workspace_dir).ok_or(
        "Este workspace todavía no tiene base de worktree; arranca o reaplica el perfil primero.",
    )?;
    lock.agents_md = Some(content).filter(|text| !text.trim().is_empty());
    profiles::write_lock(&workspace_dir, &lock)?;

    let (workspace, materialized) = materialize_and_remember(&state, &workspace, &workspace_dir)?;
    let mut outcome = outcome(workspace, materialized);
    outcome.warnings.push(
        "Las instrucciones del worktree cambian su contexto; reinicia el workspace para aplicarlas."
            .into(),
    );
    state.save_workspaces()?;
    Ok(outcome)
}

#[tauri::command]
pub async fn delete_workspace(
    state: State<'_, AppState>,
    id: String,
    remove_worktree: Option<bool>,
    force: Option<bool>,
    delete_db: Option<bool>,
) -> Result<(), String> {
    let workspace = {
        let workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        workspaces
            .iter()
            .find(|workspace| workspace.id == id)
            .cloned()
            .ok_or_else(|| format!("Workspace '{id}' no existe"))?
    };

    // Validar el worktree antes de tocar nada.
    let worktree = if workspace.mode == WorkspaceMode::Worktree && remove_worktree.unwrap_or(true) {
        let path = PathBuf::from(
            workspace
                .worktree_path
                .clone()
                .unwrap_or_else(|| workspace.project_path.clone()),
        );
        let repo_path_hint = workspace.repo_id.as_deref().and_then(|repo_id| {
            state.repos.lock().ok().and_then(|repos| {
                repos
                    .iter()
                    .find(|repo| repo.id == repo_id)
                    .map(|repo| PathBuf::from(&repo.path))
            })
        });
        let force_delete = force.unwrap_or(false);
        blocking("validar el worktree", move || {
            let repo_path = match repo_path_hint {
                Some(repo_path) => repo_path,
                None => git::toplevel(&path).map_err(|_| {
                    format!(
                        "No se pudo localizar el repo del worktree '{}'",
                        path.display()
                    )
                })?,
            };
            if path.exists() && git::is_dirty(&path) && !force_delete {
                return Err(
                    "El worktree tiene cambios sin commitear. Confirma el borrado forzado para eliminarlo; la rama se conservará."
                        .into(),
                );
            }
            Ok(Some((repo_path, path)))
        })
        .await?
    } else {
        None
    };

    let _guard = state.lifecycle.lock().await;
    let mut stopped = Vec::new();
    let mut detached = Vec::new();
    if let Ok(mut servers) = state.servers.lock() {
        let keys: Vec<String> = servers
            .iter()
            .filter(|(_, handle)| handle.workspaces.iter().any(|workspace| workspace == &id))
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            detached.push(key.clone());
            let mut empty = false;
            if let Some(handle) = servers.get_mut(&key) {
                handle.workspaces.retain(|workspace| workspace != &id);
                empty = handle.is_empty();
            }
            if empty && let Some(handle) = servers.remove(&key) {
                stopped.push(handle);
            }
        }
    }
    for handle in stopped {
        server::stop(handle).await;
    }

    if let Some(hash) = workspace.context_hash.as_deref()
        && !detached.iter().any(|key| key == hash)
    {
        detached.push(hash.to_string());
    }
    for hash in detached {
        let _ = context::detach(&state.data_dir, &hash, &id);
    }

    if let Some((repo_path, path)) = worktree {
        let force_delete = force.unwrap_or(false);
        blocking("eliminar el worktree", move || {
            if path.exists() {
                git::worktree_remove(&repo_path, &path, force_delete)?;
            }
            git::worktree_prune(&repo_path);
            Ok(())
        })
        .await?;
    }

    if delete_db.unwrap_or(false) {
        let workspace_dir = state.data_dir.join("workspaces").join(&id);
        // La DB del contexto es compartida: solo se borra si no queda ningún
        // workspace ni feature enganchado a ese contexto.
        let context_dir_to_clean = workspace.context_hash.as_deref().and_then(|hash| {
            let context_dir = context::context_dir(&state.data_dir, hash);
            let shared = state
                .workspaces
                .lock()
                .map(|workspaces| {
                    workspaces
                        .iter()
                        .any(|other| other.id != id && other.context_hash.as_deref() == Some(hash))
                })
                .unwrap_or(true)
                || context::read_meta(&context_dir)
                    .map(|meta| !meta.workspaces.is_empty())
                    .unwrap_or(false);
            (!shared).then_some(context_dir)
        });
        blocking("borrar las bases de datos del workspace", move || {
            remove_db_files(&workspace_dir);
            if let Some(context_dir) = context_dir_to_clean {
                remove_db_files(&context_dir);
            }
            Ok(())
        })
        .await?;
    }

    {
        let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        workspaces.retain(|workspace| workspace.id != id);
    }
    state.save_workspaces()
}

fn remove_db_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("opencode.db") {
            let _ = fs::remove_file(entry.path());
        }
    }
}
