//! Ciclo de vida de workspaces y contextos: arranque, parada, estado, contextos y reparación.

use super::common::{
    blocking, info_of, materialize_and_remember, materialize_workspace_in, now_ms, outcome,
    project_root, remember_context, repo_of,
};
use crate::config;
use crate::context;
use crate::context_gc::{self, ContextCandidate, ContextGcError, ContextGcOutcome, ContextGcSkip};
use crate::context_lifecycle;
use crate::git;
use crate::model::{
    ConfigOutcome, ContextRuntimeInfo, Repo, ServerInfo, Workspace, WorkspaceMode, WorktreeStatus,
};
use crate::profiles;
use crate::runner::{self, Owner};
use crate::server;
use crate::state::{AppState, ensure_workspace_dir, expand_tilde};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::State;

/// Materializa y arranca un perfil distinto del perfil por defecto del
/// workspace. El perfil es un rol: aporta agentes, modelo y filtros, pero la
/// base del worktree se conserva y no se levanta otro servidor.
#[tauri::command]
pub async fn start_profile(
    state: State<'_, AppState>,
    workspace_id: String,
    profile_id: String,
) -> Result<ServerInfo, String> {
    let workspace = state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|workspace| workspace.id == workspace_id)
        .cloned()
        .ok_or_else(|| format!("Workspace '{workspace_id}' no existe"))?;

    if workspace.profile_id.as_deref() == Some(profile_id.as_str()) {
        return start_workspace(state, workspace_id).await;
    }

    let manifest = state
        .profiles
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|profile| profile.id == profile_id)
        .cloned()
        .ok_or_else(|| format!("El perfil '{profile_id}' no existe"))?;
    let profiles_root = state.profiles_root();
    let data_dir = state.data_dir.clone();
    let workspace_dir = ensure_workspace_dir(&data_dir, &workspace_id);
    let workspace_for_profile = workspace.clone();
    let previous_hash = workspace.context_hash.clone();
    let (applied, warnings, hash, root, context_dir) =
        blocking("preparar el contexto del perfil", move || {
            let (role_lock, mut warnings) = profiles::freeze(&manifest, &profiles_root)?;
            let workspace_dir = workspace_dir;
            // La base vive en profile.lock.json del workspace. El primer
            // arranque la siembra con el perfil; a partir de ahí los roles solo
            // se suman.
            let mut base = profiles::read_lock(&workspace_dir).unwrap_or_else(|| role_lock.clone());
            profiles::merge_role_into_base(&mut base, &role_lock);
            profiles::write_lock(&workspace_dir, &base)?;

            let mut applied = workspace_for_profile;
            applied.mcp_names = base.mcps.keys().cloned().collect();
            applied.skills = base.skills.clone();
            applied.agents = base.agents.clone();
            applied.commands = base.commands.clone();
            applied.plugins = base.plugins.clone();
            applied.model = role_lock.model.clone();
            applied.models = role_lock.models.clone();

            let (global, global_error) = config::read_global_config();
            let global_dir = config::global_config_dir();
            let plan = config::plan_with_lock(&applied, Some(base.clone()), &global_dir, &global);
            let root = project_root(&applied);
            let hash = context::fingerprint_without_model(&root, &plan.config, &plan.agents_md);
            let context_dir = context::ensure(&data_dir, &hash, &root)?;
            context::migrate_db(
                &data_dir,
                previous_hash.as_deref(),
                &context_dir,
                &mut warnings,
            );
            let materialized = config::write_plan(&applied, &workspace_dir, &context_dir, &plan)?;
            warnings.extend(materialized.warnings);
            if let Some(error) = global_error {
                warnings.push(error);
            }
            Ok((applied, warnings, hash, root, context_dir))
        })
        .await?;
    {
        let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        if let Some(stored) = workspaces.iter_mut().find(|item| item.id == workspace_id) {
            stored.mcp_names = applied.mcp_names.clone();
            stored.skills = applied.skills.clone();
            stored.agents = applied.agents.clone();
            stored.commands = applied.commands.clone();
            stored.plugins = applied.plugins.clone();
            stored.model = applied.model.clone();
            stored.models = applied.models.clone();
            stored.updated_at = now_ms();
        }
    }
    for warning in &warnings {
        eprintln!("[opentemplates] {}", warning);
    }
    remember_context(&state, &workspace_id, &hash)?;
    state.save_workspaces()?;
    context::attach(&state.data_dir, &hash, &root, &workspace_id)?;
    let mut info = runner::ensure_server(
        &state,
        &applied,
        &hash,
        &context_dir,
        Owner::Workspace(workspace_id.clone()),
    )
    .await?;
    // El modelo es por sesión; el servidor es el del worktree.
    info.model = applied.model.clone();
    info.models = applied.models.clone();
    Ok(info)
}

/// Siembra la base del worktree si aún no existe. La base es del repo y queda
/// congelada: a partir de aquí solo una actualización explícita la cambia.
pub(crate) fn seed_missing_base(
    repos: &[Repo],
    profiles_list: &[crate::model::ProfileManifest],
    profiles_root: &Path,
    workspace: &Workspace,
    workspace_dir: &Path,
) -> Result<Vec<String>, String> {
    if profiles::read_lock(workspace_dir).is_some() {
        return Ok(Vec::new());
    }
    let profile_id = workspace
        .repo_id
        .as_ref()
        .and_then(|repo_id| {
            repos
                .iter()
                .find(|repo| &repo.id == repo_id)
                .and_then(|repo| repo.profile_id.clone())
        })
        .or_else(|| workspace.profile_id.clone());
    let Some(profile_id) = profile_id else {
        return Ok(Vec::new());
    };
    let manifest = profiles_list
        .iter()
        .find(|profile| profile.id == profile_id)
        .cloned();
    let Some(manifest) = manifest else {
        return Ok(vec![format!(
            "El perfil '{profile_id}' ya no existe; el worktree no tiene base."
        )]);
    };
    let (lock, warnings) = profiles::freeze(&manifest, profiles_root)?;
    profiles::write_lock(workspace_dir, &lock)?;
    Ok(warnings)
}

#[tauri::command]
pub async fn start_workspace(state: State<'_, AppState>, id: String) -> Result<ServerInfo, String> {
    let workspace = state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|w| w.id == id)
        .cloned()
        .ok_or_else(|| format!("Workspace '{id}' no existe"))?;

    let data_dir = state.data_dir.clone();
    let workspace_dir = ensure_workspace_dir(&data_dir, &id);
    let repos = state
        .repos
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    let profiles_list = state
        .profiles
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    let profiles_root = state.profiles_root();
    let workspace_for_prepare = workspace.clone();
    let workspace_dir_for_prepare = workspace_dir.clone();
    let data_dir_for_prepare = data_dir.clone();
    let (hash, materialized) = blocking("preparar el workspace", move || {
        let mut warnings = seed_missing_base(
            &repos,
            &profiles_list,
            &profiles_root,
            &workspace_for_prepare,
            &workspace_dir_for_prepare,
        )?;
        let (hash, mut materialized) = materialize_workspace_in(
            &data_dir_for_prepare,
            &workspace_for_prepare,
            &workspace_dir_for_prepare,
        )?;
        warnings.append(&mut materialized.warnings);
        materialized.warnings = warnings;
        Ok((hash, materialized))
    })
    .await?;
    for warning in &materialized.warnings {
        eprintln!("[opentemplates] {}", warning);
    }
    let workspace = remember_context(&state, &id, &hash)?;
    let root = project_root(&workspace);
    context::attach(&state.data_dir, &hash, &root, &id)?;

    // Si el workspace cambió de huella (reaplicar, cambiar selección), se
    // desengancha de los contextos anteriores antes de usar el nuevo.
    let mut stale = Vec::new();
    {
        let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
        let previous: Vec<String> = servers
            .iter()
            .filter(|(key, handle)| {
                key.as_str() != hash && handle.workspaces.iter().any(|workspace| workspace == &id)
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in previous {
            let mut empty = false;
            if let Some(handle) = servers.get_mut(&key) {
                handle.workspaces.retain(|workspace| workspace != &id);
                empty = handle.is_empty();
            }
            if empty && let Some(handle) = servers.remove(&key) {
                stale.push(handle);
            }
        }
    }
    for handle in stale {
        server::stop(handle).await;
    }

    let context_dir = context::context_dir(&state.data_dir, &hash);
    let info = runner::ensure_server(
        &state,
        &workspace,
        &hash,
        &context_dir,
        Owner::Workspace(id.clone()),
    )
    .await?;
    state.save_workspaces()?;
    Ok(info)
}

#[tauri::command]
pub async fn stop_workspace(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _guard = state.lifecycle.lock().await;
    let mut stopped = Vec::new();
    let mut hashes = Vec::new();
    {
        let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
        let keys: Vec<String> = servers
            .iter()
            .filter(|(_, handle)| handle.workspaces.iter().any(|workspace| workspace == &id))
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            hashes.push(key.clone());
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
    if hashes.is_empty()
        && let Some(hash) = state.workspaces.lock().ok().and_then(|workspaces| {
            workspaces
                .iter()
                .find(|workspace| workspace.id == id)
                .and_then(|workspace| workspace.context_hash.clone())
        })
    {
        hashes.push(hash);
    }
    for hash in hashes {
        let _ = context::detach(&state.data_dir, &hash, &id);
    }
    Ok(())
}

#[tauri::command]
pub fn workspace_status(state: State<'_, AppState>) -> Result<Vec<ServerInfo>, String> {
    let now = server::now_ms();
    let mut degraded = Vec::new();
    let mut result = Vec::new();
    {
        let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
        for (hash, handle) in servers.iter_mut() {
            if handle.state != server::ContextProcessState::Active {
                continue;
            }
            if !server::is_alive(handle) {
                if handle.is_empty() {
                    degraded.push((hash.clone(), true));
                    continue;
                }
                handle.take_child();
                handle.mark_suspended(now, handle.last_freed_bytes);
                degraded.push((hash.clone(), false));
                continue;
            }
            let workspace_ids = handle.workspaces.clone();
            for workspace_id in workspace_ids {
                if let Some(info) = info_of(&workspace_id, handle) {
                    result.push(info);
                }
            }
        }
        let remove: Vec<String> = degraded
            .iter()
            .filter(|(_, empty)| *empty)
            .map(|(hash, _)| hash.clone())
            .collect();
        for hash in remove {
            servers.remove(&hash);
        }
    }
    for (hash, empty) in degraded {
        if !empty {
            let _ = context::mark_suspended(&state.data_dir, &hash, now, None);
        }
    }
    Ok(result)
}

/// Estado de todos los contextos, incluidos suspendidos y en arranque.
#[tauri::command]
pub fn context_runtime_status(
    state: State<'_, AppState>,
) -> Result<Vec<ContextRuntimeInfo>, String> {
    context_lifecycle::runtime_status(&state)
}

/// Alta, renovación o baja de un lease de actividad de la UI.
#[tauri::command]
pub async fn context_lease_set(
    state: State<'_, AppState>,
    context_hash: String,
    lease_id: String,
    reason: String,
    active: bool,
) -> Result<(), String> {
    context_lifecycle::set_lease(&state, &context_hash, &lease_id, &reason, active).await
}

/// Referencias vivas que protegen un contexto: ids de workspaces y features,
/// más los `contextHash` que los workspaces guardan para su próxima arranque.
pub(crate) fn context_live_refs(state: &AppState) -> Result<context_gc::LiveRefs, String> {
    let workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
    let features = state.features.lock().map_err(|_| "estado bloqueado")?;
    let mut owners: HashSet<String> = workspaces
        .iter()
        .map(|workspace| workspace.id.clone())
        .collect();
    owners.extend(features.iter().map(|feature| feature.id.clone()));
    Ok(context_gc::LiveRefs::new(
        owners,
        workspaces
            .iter()
            .filter_map(|workspace| workspace.context_hash.clone()),
    ))
}

pub(crate) fn live_context_hashes(state: &AppState) -> Result<HashSet<String>, String> {
    let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
    let mut live = HashSet::new();
    for (hash, handle) in servers.iter_mut() {
        let keeps_owners = !handle.is_empty();
        let alive = server::is_alive(handle);
        if alive
            || handle.state == server::ContextProcessState::Starting
            || (keeps_owners
                && matches!(
                    handle.state,
                    server::ContextProcessState::Suspended | server::ContextProcessState::Active
                ))
        {
            live.insert(hash.clone());
        }
    }
    Ok(live)
}

/// Vista previa de contextos sin uso. No borra, no para ni escribe nada.
#[tauri::command]
pub fn context_candidates(state: State<'_, AppState>) -> Result<Vec<ContextCandidate>, String> {
    let refs = context_live_refs(&state)?;
    let live = live_context_hashes(&state)?;
    Ok(context_gc::collect_candidates(
        &state.data_dir,
        &refs,
        &live,
    ))
}

/// Borra contextos concretos, revalidando referencias y servidores. Un servidor
/// huérfano (sin dueños) se para antes; uno activo bloquea el borrado.
#[tauri::command]
pub async fn delete_contexts(
    state: State<'_, AppState>,
    hashes: Vec<String>,
) -> Result<ContextGcOutcome, String> {
    let _guard = state.lifecycle.lock().await;
    let mut outcome = ContextGcOutcome::default();
    let mut seen = HashSet::new();
    for hash in hashes {
        if !seen.insert(hash.clone()) {
            continue;
        }

        let refs = context_live_refs(&state)?;
        let decision = {
            let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
            let presence = match servers.get_mut(&hash) {
                Some(handle) => context_gc::server_presence(handle),
                None => context_gc::ServerPresence::Absent,
            };
            // Decidir con el lock del runner tomado: si otro comando engancha
            // un dueño en este instante, espera y luego la revalidación lo
            // protege.
            match context_gc::plan_delete(&state.data_dir, &hash, &refs, presence) {
                Ok(plan) => {
                    let removed = servers.remove(&hash);
                    let stoppable = if presence == context_gc::ServerPresence::Orphan {
                        removed
                    } else {
                        // Un suspendido sin dueños no tiene proceso; solo hay
                        // que soltar su handle antes de borrar la carpeta.
                        removed.filter(|handle| handle.state == server::ContextProcessState::Active)
                    };
                    Ok((plan, stoppable))
                }
                Err(reason) => Err(reason),
            }
        };
        let (plan, stoppable) = match decision {
            Ok(decision) => decision,
            Err(reason) => {
                outcome.skipped.push(ContextGcSkip { hash, reason });
                continue;
            }
        };

        if plan == context_gc::DeletePlan::StopServerThenDelete
            && let Some(handle) = stoppable
        {
            server::stop(handle).await;
        }

        // Revalidar justo antes de borrar: entre la vista previa y este punto
        // pudo arrancar un workspace o una feature.
        let refs = context_live_refs(&state)?;
        if let Err(reason) = context_gc::validate_for_delete(&state.data_dir, &hash, &refs) {
            outcome.skipped.push(ContextGcSkip { hash, reason });
            continue;
        }
        let data_dir = state.data_dir.clone();
        let hash_to_remove = hash.clone();
        match blocking("borrar el contexto", move || {
            context_gc::remove_context(&data_dir, &hash_to_remove)
        })
        .await
        {
            Ok(freed) => {
                outcome.freed_bytes += freed;
                outcome.deleted.push(hash);
            }
            Err(message) => outcome.errors.push(ContextGcError { hash, message }),
        }
    }
    Ok(outcome)
}

#[tauri::command]
pub fn worktree_status(state: State<'_, AppState>, id: String) -> Result<WorktreeStatus, String> {
    let workspace = state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|workspace| workspace.id == id)
        .cloned()
        .ok_or_else(|| format!("Workspace '{id}' no existe"))?;
    let path = workspace
        .worktree_path
        .clone()
        .unwrap_or_else(|| workspace.project_path.clone());
    let exists = Path::new(&path).is_dir();
    Ok(WorktreeStatus {
        exists,
        dirty: exists && git::is_dirty(Path::new(&path)),
        branch: workspace.branch,
        path,
    })
}

/// Repara un workspace `worktree` en estado `missing`: recrea su worktree
/// reutilizando el repo (`repoId`), la ruta (`worktreePath`/`projectPath`) y la
/// rama (`branch`) guardados. Si la rama local ya no existe, la recrea desde
/// la base guardada (`baseBranch`) o la rama principal del repo. No se borra
/// nada y no se toca una carpeta existente con contenido. Solo `worktree`;
/// `adhoc` y `principal` se rechazan.
#[tauri::command]
pub fn repair_workspace(state: State<'_, AppState>, id: String) -> Result<ConfigOutcome, String> {
    repair_workspace_inner(&state, &id)
}

pub(crate) fn repair_workspace_inner(state: &AppState, id: &str) -> Result<ConfigOutcome, String> {
    let workspace = state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|workspace| workspace.id == id)
        .cloned()
        .ok_or_else(|| format!("Workspace '{id}' no existe"))?;

    if workspace.mode != WorkspaceMode::Worktree {
        return Err(
            "Solo se pueden reparar workspaces de tipo worktree; los workspaces adhoc y principal no se tocan.".into(),
        );
    }

    // Repo guardado: repoId + registro + carpeta + repositorio git.
    let repo_id = workspace
        .repo_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            "Falta el repositorio (repoId) del workspace; no se puede reparar el worktree."
                .to_string()
        })?;
    let repo = repo_of(state, repo_id)?;
    let repo_path = PathBuf::from(&repo.path);
    if !repo_path.is_dir() {
        return Err(format!(
            "El repositorio '{}' no existe en disco.",
            repo.path
        ));
    }
    git::toplevel(&repo_path).map_err(|_| format!("'{}' no es un repositorio git.", repo.path))?;

    // Rama guardada: sin rama no hay nada que montar ni recrear.
    let branch = workspace
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            "Falta la rama guardada del workspace; no se puede reparar el worktree.".to_string()
        })?
        .to_string();

    // Ruta destino guardada. Nunca tocar una carpeta existente con contenido.
    let target_raw = workspace
        .worktree_path
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| workspace.project_path.trim());
    if target_raw.is_empty() {
        return Err("Falta la ruta guardada del worktree; no se puede reparar.".into());
    }
    let target_path = expand_tilde(target_raw);
    if target_path.exists() {
        return Err(format!(
            "La ruta '{}' está ocupada; no se tocará. Libérala manualmente antes de reparar.",
            target_path.display()
        ));
    }

    // Limpiar solo una entrada `git worktree` obsoleta en esta ruta (carpeta ya
    // ausente): sin `--force`, sin tocar rutas existentes ni ramas, ignorando
    // error si no estaba registrada.
    let _ = git::worktree_remove(&repo_path, &target_path, false);

    // La rama no puede estar checked out en otro worktree.
    if let Some(other) = git::branch_in_use(&repo_path, &branch) {
        return Err(format!(
            "La rama '{branch}' ya está en uso en '{}'.",
            other.display()
        ));
    }

    if git::local_branch_exists(&repo_path, &branch) {
        // Rama local presente: montar el worktree sobre ella, sin tocarla.
        git::worktree_add(&repo_path, &target_path, &branch, "", true)?;
    } else {
        // Rama ausente: recrearla desde la base guardada o la rama principal.
        let base = recreate_base(&repo_path, &repo, workspace.base_branch.as_deref(), &branch)?;
        git::worktree_add(&repo_path, &target_path, &branch, &base, false)?;
    }

    // Estado del workspace + contexto materializado.
    let mut workspace = workspace;
    let target = target_path.to_string_lossy().to_string();
    workspace.project_path = target.clone();
    workspace.worktree_path = Some(target);
    workspace.missing = false;
    workspace.updated_at = now_ms();
    {
        let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        let slot = workspaces
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or_else(|| format!("Workspace '{id}' no existe"))?;
        *slot = workspace.clone();
    }

    let workspace_dir = ensure_workspace_dir(&state.data_dir, &workspace.id);
    let (refreshed, materialized) = materialize_and_remember(state, &workspace, &workspace_dir)?;
    state.save_workspaces()?;
    Ok(outcome(refreshed, materialized))
}

/// Base para recrear una rama ausente: base guardada si verifica, si no la
/// rama principal del repo (`origin/<main>` preferido si hay remoto).
pub(crate) fn recreate_base(
    repo_path: &Path,
    repo: &Repo,
    saved_base: Option<&str>,
    branch: &str,
) -> Result<String, String> {
    if let Some(saved) = saved_base.map(str::trim).filter(|value| !value.is_empty())
        && saved != branch
        && git::ref_exists(repo_path, saved)
    {
        return Ok(saved.to_string());
    }

    let main = repo.main_branch.trim();
    let main = if main.is_empty() { "main" } else { main };
    let has_remote = git::remote_url(repo_path).is_some();
    // Candidatos en orden: origin/<main> (si hay remoto), <main> local, recomputada.
    let mut candidates: Vec<String> = Vec::new();
    if has_remote {
        candidates.push(format!("origin/{main}"));
    }
    candidates.push(main.to_string());
    let recomputed = git::main_branch(repo_path);
    if recomputed != main {
        candidates.push(recomputed);
    }
    for candidate in &candidates {
        if git::ref_exists(repo_path, candidate) {
            return Ok(candidate.clone());
        }
    }
    Err(format!(
        "No se puede recrear la rama '{branch}': no se encuentra la base guardada ni la rama principal '{main}'."
    ))
}

#[tauri::command]
pub fn workspace_log(state: State<'_, AppState>, id: String, lines: Option<usize>) -> String {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return String::new();
    }
    let hash = state
        .servers
        .lock()
        .ok()
        .and_then(|servers| {
            servers
                .values()
                .find(|handle| handle.workspaces.iter().any(|workspace| workspace == &id))
                .map(|handle| handle.context_hash.clone())
        })
        .or_else(|| {
            state.workspaces.lock().ok().and_then(|workspaces| {
                workspaces
                    .iter()
                    .find(|workspace| workspace.id == id)
                    .and_then(|workspace| workspace.context_hash.clone())
            })
        });
    let path = match hash {
        Some(hash) => context::context_dir(&state.data_dir, &hash).join("logs/server.log"),
        None => state
            .data_dir
            .join("workspaces")
            .join(&id)
            .join("logs/server.log"),
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return String::new();
    };
    let take = lines.unwrap_or(200);
    let all: Vec<&str> = raw.lines().collect();
    all[all.len().saturating_sub(take)..].join("\n")
}
