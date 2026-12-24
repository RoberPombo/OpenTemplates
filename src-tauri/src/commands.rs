use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::config;
use crate::context;
use crate::context_gc::{self, ContextCandidate, ContextGcError, ContextGcOutcome, ContextGcSkip};
use crate::context_lifecycle;
use crate::git;
use crate::library;
use crate::model::{
    AppSettings, Bootstrap, ConfigOutcome, ContextRuntimeInfo, CreatePullRequestInput,
    CreateWorkspaceInput, Feature, FeatureArtifact, FeatureDeleteOutcome, FeatureDeletePreview,
    FeatureProvisionOutcome, GhStatus, GitCommitResult, GitCommitSummary, GitHubIssue,
    GitMergeResult, GitPushResult, GitStatusOutput, Library, McpInfo, ModelCost, ModelDetail,
    ModelLimit, ProfileManifest, PullRequestCheck, PullRequestInfo, Repo, ServerInfo, SkillInfo,
    SkillRef, Subprofile, Workspace, WorkspaceMode, WorktreeStatus,
};
use crate::preview::{self, PreviewProbe};
use crate::preview_proxy::{self, PreviewProxySession};
use crate::profiles;
use crate::runner::{self, Owner};
use crate::server;
use crate::state::{AppState, SessionFileMode, ensure_workspace_dir, expand_tilde};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn find_opencode_bin() -> Option<PathBuf> {
    runner::find_opencode_bin()
}

fn info_of(workspace_id: &str, handle: &mut server::ServerHandle) -> Option<ServerInfo> {
    runner::info_for(&Owner::Workspace(workspace_id.to_string()), handle)
}

fn repo_of(state: &AppState, id: &str) -> Result<Repo, String> {
    state
        .repos
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .iter()
        .find(|repo| repo.id == id)
        .cloned()
        .ok_or_else(|| format!("El repositorio '{id}' no existe"))
}

fn repo_from_path(path: &Path) -> Result<Repo, String> {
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

fn materialize_workspace(
    state: &AppState,
    workspace: &Workspace,
    workspace_dir: &Path,
) -> Result<(String, config::Materialized), String> {
    let root = project_root(workspace);
    let context = runner::materialize(&state.data_dir, workspace, workspace_dir, &root)?;
    let mut materialized = context.materialized;
    // Al pasar a un contexto por worktree cambia la huella; la DB del contexto
    // anterior se copia para no perder las sesiones vivas.
    context::migrate_db(
        &state.data_dir,
        workspace.context_hash.as_deref(),
        &context.dir,
        &mut materialized.warnings,
    );
    // Los workspaces anteriores guardaban su DB en workspaces/<id>.
    context::migrate_legacy_db(
        &state.data_dir.join("workspaces").join(&workspace.id),
        &context.dir,
        &mut materialized.warnings,
    );
    Ok((context.hash, materialized))
}

fn materialize_and_remember(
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
fn project_root(workspace: &Workspace) -> String {
    std::fs::canonicalize(&workspace.project_path)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|_| workspace.project_path.clone())
}

/// Recuerda en el workspace la huella que acaba de materializarse.
fn remember_context(state: &AppState, workspace_id: &str, hash: &str) -> Result<Workspace, String> {
    let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
    let workspace = workspaces
        .iter_mut()
        .find(|workspace| workspace.id == workspace_id)
        .ok_or_else(|| format!("Workspace '{workspace_id}' no existe"))?;
    workspace.context_hash = Some(hash.to_string());
    workspace.updated_at = now_ms();
    Ok(workspace.clone())
}

fn outcome(workspace: Workspace, materialized: config::Materialized) -> ConfigOutcome {
    ConfigOutcome {
        workspace,
        config_path: materialized.config_path.to_string_lossy().to_string(),
        agents_path: materialized.agents_path.to_string_lossy().to_string(),
        warnings: materialized.warnings,
    }
}

fn conflicts(workspaces: &[Workspace], candidate: &Workspace) -> Vec<String> {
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

fn profile_pending_for(state: &AppState, workspace: &Workspace) -> bool {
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

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> Bootstrap {
    let mut running = Vec::new();
    if let Ok(mut servers) = state.servers.lock() {
        let dead: Vec<String> = servers
            .iter_mut()
            .filter_map(|(id, handle)| (!server::is_alive(handle)).then(|| id.clone()))
            .collect();
        for id in dead {
            servers.remove(&id);
        }
        for handle in servers.values_mut() {
            let workspace_ids = handle.workspaces.clone();
            for workspace_id in workspace_ids {
                if let Some(info) = info_of(&workspace_id, handle) {
                    running.push(info);
                }
            }
        }
    }

    let mut workspaces = state
        .workspaces
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    for workspace in &mut workspaces {
        workspace.missing = !Path::new(&workspace.project_path).is_dir();
        workspace.profile_pending = profile_pending_for(&state, workspace);
    }
    let repos = state
        .repos
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    let mut profiles = state
        .profiles
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    profiles.sort_by_key(|a| a.name.to_lowercase());
    let mut subprofiles = state
        .subprofiles
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    subprofiles.sort_by_key(|a| a.name.to_lowercase());
    let settings = state
        .settings
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    let worktrees_root = state.worktrees_root().to_string_lossy().to_string();
    let notices = state
        .notices
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    let bin = find_opencode_bin();

    Bootstrap {
        workspaces,
        repos,
        profiles,
        subprofiles,
        settings,
        worktrees_root,
        running,
        data_dir: state.data_dir.to_string_lossy().to_string(),
        opencode_bin: bin.as_ref().map(|p| p.to_string_lossy().to_string()),
        error: bin.is_none().then(runner::bin_error),
        notices,
    }
}

#[tauri::command]
pub fn list_library() -> Library {
    library::scan()
}

#[tauri::command]
pub fn list_mcps() -> Vec<McpInfo> {
    config::list_mcps()
}

#[tauri::command]
pub fn list_skills(project_path: Option<String>) -> Vec<SkillInfo> {
    library::list_skills(project_path.as_deref())
}

fn json_text(value: Option<&serde_json::Value>) -> Option<String> {
    value
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
}

fn json_flag(value: Option<&serde_json::Value>) -> Option<bool> {
    value.and_then(serde_json::Value::as_bool)
}

fn json_count(value: Option<&serde_json::Value>) -> Option<u64> {
    value.and_then(serde_json::Value::as_u64)
}

fn json_amount(value: Option<&serde_json::Value>) -> Option<f64> {
    value.and_then(serde_json::Value::as_f64)
}

fn json_texts(value: Option<&serde_json::Value>) -> Vec<String> {
    value
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn model_detail(key: &str, registry: &serde_json::Value) -> ModelDetail {
    let (provider_id, id) = key.split_once('/').unwrap_or((key, key));
    let entry = registry
        .get(provider_id)
        .and_then(|provider| provider.get("models"))
        .and_then(|models| models.get(id));

    let cost = entry.and_then(|model| model.get("cost")).and_then(|value| {
        let input = json_amount(value.get("input"));
        let output = json_amount(value.get("output"));
        let cache_read = json_amount(value.get("cache_read"));
        let cache_write = json_amount(value.get("cache_write"));
        (input.is_some() || output.is_some() || cache_read.is_some() || cache_write.is_some())
            .then_some(ModelCost {
                input,
                output,
                cache_read,
                cache_write,
            })
    });
    let limit = entry
        .and_then(|model| model.get("limit"))
        .and_then(|value| {
            let context = json_count(value.get("context"));
            let input = json_count(value.get("input"));
            let output = json_count(value.get("output"));
            (context.is_some() || input.is_some() || output.is_some()).then_some(ModelLimit {
                context,
                input,
                output,
            })
        });
    let modalities = entry.and_then(|model| model.get("modalities"));

    ModelDetail {
        key: key.to_string(),
        provider_id: provider_id.to_string(),
        id: id.to_string(),
        name: entry
            .and_then(|model| json_text(model.get("name")))
            .unwrap_or_else(|| id.to_string()),
        description: entry.and_then(|model| json_text(model.get("description"))),
        family: entry.and_then(|model| json_text(model.get("family"))),
        reasoning: entry.and_then(|model| json_flag(model.get("reasoning"))),
        tools: entry.and_then(|model| json_flag(model.get("tool_call"))),
        attachment: entry.and_then(|model| json_flag(model.get("attachment"))),
        temperature: entry.and_then(|model| json_flag(model.get("temperature"))),
        input_modalities: json_texts(modalities.and_then(|value| value.get("input"))),
        output_modalities: json_texts(modalities.and_then(|value| value.get("output"))),
        cost,
        limit,
        knowledge: entry.and_then(|model| json_text(model.get("knowledge"))),
        release_date: entry.and_then(|model| json_text(model.get("release_date"))),
        last_updated: entry.and_then(|model| json_text(model.get("last_updated"))),
        status: entry.and_then(|model| json_text(model.get("status"))),
        open_weights: entry.and_then(|model| json_flag(model.get("open_weights"))),
    }
}

/// Modelos a los que dan acceso las suscripciones y proveedores configurados
/// en opencode, con la ficha que opencode cachea de models.dev.
#[tauri::command]
pub async fn list_available_models() -> Result<Vec<ModelDetail>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let bin = find_opencode_bin().ok_or_else(runner::bin_error)?;
        let output = std::process::Command::new(bin)
            .arg("models")
            .env_remove("OPENCODE_CONFIG")
            .env_remove("OPENCODE_CONFIG_CONTENT")
            .env_remove("OPENCODE_CONFIG_DIR")
            .env_remove("OPENCODE_SESSION_ID")
            .env_remove("OPENCODE_PASSWORD")
            .env_remove("OPENCODE_SERVER_PASSWORD")
            .output()
            .map_err(|e| format!("No se pudo ejecutar opencode models: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr.trim();
            return Err(if detail.is_empty() {
                format!("opencode models terminó con {}", output.status)
            } else {
                detail.to_string()
            });
        }
        let registry = dirs::cache_dir()
            .map(|dir| dir.join("opencode").join("models.json"))
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .unwrap_or(serde_json::Value::Null);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut models: Vec<String> = stdout
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && line.contains('/'))
            .map(str::to_string)
            .collect();
        models.sort();
        models.dedup();
        Ok(models
            .iter()
            .map(|key| model_detail(key, &registry))
            .collect())
    })
    .await
    .map_err(|e| format!("No se pudo listar los modelos: {e}"))?
}

// ---------------------------------------------------------------------------
// Repos
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_repos(state: State<'_, AppState>) -> Vec<Repo> {
    state
        .repos
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub fn add_repo(state: State<'_, AppState>, path: String) -> Result<Repo, String> {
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
    state.save()?;
    Ok(repo)
}

/// Candidatos de configuración ignorada del checkout de un repo registrado.
/// Solo devuelve rutas y tipo; nunca contenido.
#[tauri::command]
pub fn detect_bootstrap_candidates(
    state: State<'_, AppState>,
    repo_id: String,
) -> Result<crate::bootstrap_candidates::BootstrapDetection, String> {
    let repo = repo_of(&state, &repo_id)?;
    crate::bootstrap_candidates::detect(Path::new(&repo.path))
}

#[tauri::command]
pub fn refresh_repo(state: State<'_, AppState>, id: String) -> Result<Repo, String> {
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
    state.save()?;
    Ok(repo)
}

#[tauri::command]
pub fn update_repo_profile(
    state: State<'_, AppState>,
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
    state.save()?;
    Ok(repo)
}

#[tauri::command]
pub fn remove_repo(state: State<'_, AppState>, id: String) -> Result<(), String> {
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
    state.save()
}

// ---------------------------------------------------------------------------
// Templates
// ---------------------------------------------------------------------------

fn normalize_profile_id(raw: &str) -> Result<String, String> {
    let id = raw.trim();
    if id.is_empty() || id == "." || id == ".." {
        return Err("El perfil necesita un identificador".into());
    }
    if !id
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.')
        || id.contains("..")
    {
        return Err(
            "El identificador del perfil solo admite letras, números, guiones, guiones bajos y puntos"
                .into(),
        );
    }
    Ok(id.to_string())
}

/// Proveedores propios declarados en `providers` de la config global.
#[tauri::command]
pub fn list_provider_ids() -> Vec<String> {
    let (global, _) = config::read_global_config();
    config::provider_ids(&global)
}

#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> Vec<ProfileManifest> {
    let mut items = state
        .profiles
        .lock()
        .map(|profiles| profiles.clone())
        .unwrap_or_default();
    items.sort_by_key(|a| a.name.to_lowercase());
    items
}

fn persist_profile(
    state: &AppState,
    mut manifest: ProfileManifest,
) -> Result<ProfileManifest, String> {
    manifest.id = normalize_profile_id(&manifest.id)?;
    manifest.name = manifest.name.trim().to_string();
    if manifest.name.is_empty() {
        return Err("El perfil necesita un nombre".into());
    }
    let existing = profiles::read_manifest(&state.profiles_root(), &manifest.id);
    // Guardar el perfil incrementa su revisión. Es un contador del catálogo y
    // las instrucciones, no la versión que el usuario escriba en el formulario.
    manifest.version = match &existing {
        Some(previous) => previous.version.saturating_add(1),
        None => manifest.version.max(1),
    };
    let mut models: Vec<String> = Vec::new();
    for model in manifest.models.drain(..) {
        let model = model.trim().to_string();
        if !model.is_empty() && !models.contains(&model) {
            models.push(model);
        }
    }
    manifest.models = models;
    manifest.model = manifest
        .model
        .map(|model| model.trim().to_string())
        .filter(|model| !model.is_empty());
    if let Some(model) = manifest.model.clone()
        && !manifest.models.contains(&model)
    {
        manifest.models.insert(0, model);
    }
    if manifest.model.is_none() {
        manifest.model = manifest.models.first().cloned();
    }
    manifest.provider_discovery = manifest
        .provider_discovery
        .into_iter()
        .filter_map(|(provider, format)| {
            let provider = provider.trim().to_string();
            (!provider.is_empty()).then_some((provider, format))
        })
        .collect();
    let root = state.profiles_root();
    manifest.created_at = existing
        .as_ref()
        .map(|item| item.created_at)
        .unwrap_or_else(now_ms);
    manifest.updated_at = now_ms();
    profiles::save_manifest(&root, &manifest)?;

    {
        let mut stored = state.profiles.lock().map_err(|_| "estado bloqueado")?;
        match stored.iter_mut().find(|item| item.id == manifest.id) {
            Some(item) => *item = manifest.clone(),
            None => stored.push(manifest.clone()),
        }
        stored.sort_by_key(|a| a.name.to_lowercase());
    }
    state.save()?;
    Ok(manifest)
}

#[tauri::command]
pub fn save_profile(
    state: State<'_, AppState>,
    manifest: ProfileManifest,
) -> Result<ProfileManifest, String> {
    persist_profile(&state, manifest)
}

/// Crea un perfil copiando el contenido del perfil de origen (assets propios,
/// AGENTS.md y mcps.json) y guardando el manifiesto nuevo. El manifiesto de
/// origen no se copia: el destino usa el id, nombre y modelo recibidos.
#[tauri::command]
pub fn duplicate_profile(
    state: State<'_, AppState>,
    source_id: String,
    manifest: ProfileManifest,
) -> Result<ProfileManifest, String> {
    let source_id = normalize_profile_id(&source_id)?;
    let mut manifest = manifest;
    manifest.id = normalize_profile_id(&manifest.id)?;
    if manifest.id == source_id {
        return Err("El perfil duplicado necesita un identificador distinto".into());
    }
    let root = state.profiles_root();
    if profiles::read_manifest(&root, &source_id).is_none() {
        return Err(format!("El perfil de origen '{source_id}' no existe"));
    }
    let dest_id = manifest.id.clone();
    profiles::copy_profile_dir(&root, &source_id, &dest_id)?;
    match persist_profile(&state, manifest) {
        Ok(saved) => Ok(saved),
        Err(error) => {
            let _ = profiles::remove_profile_dir(&root, &dest_id);
            Err(error)
        }
    }
}

#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, id: String) -> Result<(), String> {
    profiles::remove_profile_dir(&state.profiles_root(), &id)?;
    {
        let mut stored = state.profiles.lock().map_err(|_| "estado bloqueado")?;
        stored.retain(|item| item.id != id);
    }
    state.save()
}

#[tauri::command]
pub fn profile_agents_md(state: State<'_, AppState>, id: String) -> String {
    profiles::read_agents_md(&state.profiles_root(), &id)
}

#[tauri::command]
pub fn save_profile_agents_md(
    state: State<'_, AppState>,
    id: String,
    content: String,
) -> Result<String, String> {
    profiles::write_agents_md(&state.profiles_root(), &id, &content)?;
    Ok(content)
}

#[tauri::command]
pub fn profile_global_agents_md(state: State<'_, AppState>, id: String) -> String {
    profiles::read_global_agents_md(&state.profiles_root(), &id)
}

#[tauri::command]
pub fn save_profile_global_agents_md(
    state: State<'_, AppState>,
    id: String,
    content: String,
) -> Result<String, String> {
    profiles::write_global_agents_md(&state.profiles_root(), &id, &content)?;
    Ok(content)
}

/// AGENTS.md real que opencode carga para todos los contextos de esta máquina.
#[tauri::command]
pub fn machine_agents_md() -> String {
    fs::read_to_string(config::global_config_dir().join("AGENTS.md")).unwrap_or_default()
}

#[tauri::command]
pub fn save_machine_agents_md(content: String) -> Result<(), String> {
    let dir = config::global_config_dir();
    fs::create_dir_all(&dir)
        .map_err(|error| format!("No se pudo crear {}: {error}", dir.display()))?;
    let path = dir.join("AGENTS.md");
    fs::write(&path, content)
        .map_err(|error| format!("No se pudo escribir {}: {error}", path.display()))
}

/// AGENTS.md real del repo asignado al perfil.
#[tauri::command]
pub fn repo_agents_md(state: State<'_, AppState>, repo_id: String) -> String {
    let Ok(repo) = repo_of(&state, &repo_id) else {
        return String::new();
    };
    fs::read_to_string(Path::new(&repo.path).join("AGENTS.md")).unwrap_or_default()
}

#[tauri::command]
pub fn save_repo_agents_md(
    state: State<'_, AppState>,
    repo_id: String,
    content: String,
) -> Result<(), String> {
    let repo = repo_of(&state, &repo_id)?;
    let path = Path::new(&repo.path).join("AGENTS.md");
    fs::write(&path, content)
        .map_err(|error| format!("No se pudo escribir {}: {error}", path.display()))
}

// ---------------------------------------------------------------------------
// Subperfiles de target
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_subprofiles(state: State<'_, AppState>) -> Vec<Subprofile> {
    let mut items = state
        .subprofiles
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    items.sort_by_key(|a| a.name.to_lowercase());
    items
}

fn persist_subprofile(state: &AppState, mut subprofile: Subprofile) -> Result<Subprofile, String> {
    subprofile.id = normalize_profile_id(&subprofile.id)?;
    subprofile.name = subprofile.name.trim().to_string();
    if subprofile.name.is_empty() {
        return Err("El subperfil necesita un nombre".into());
    }
    let mut stored = state.subprofiles.lock().map_err(|_| "estado bloqueado")?;
    let existing = stored.iter().find(|item| item.id == subprofile.id).cloned();
    subprofile.version = match existing {
        Some(previous) => previous.version.saturating_add(1),
        None => subprofile.version.max(1),
    };
    subprofile.created_at = stored
        .iter()
        .find(|item| item.id == subprofile.id)
        .map(|item| item.created_at)
        .unwrap_or_else(now_ms);
    subprofile.updated_at = now_ms();
    match stored.iter_mut().find(|item| item.id == subprofile.id) {
        Some(item) => *item = subprofile.clone(),
        None => stored.push(subprofile.clone()),
    }
    stored.sort_by_key(|a| a.name.to_lowercase());
    drop(stored);
    state.save()?;
    Ok(subprofile)
}

#[tauri::command]
pub fn save_subprofile(
    state: State<'_, AppState>,
    subprofile: Subprofile,
) -> Result<Subprofile, String> {
    persist_subprofile(&state, subprofile)
}

#[tauri::command]
pub fn delete_subprofile(state: State<'_, AppState>, id: String) -> Result<(), String> {
    {
        let features = state.features.lock().map_err(|_| "estado bloqueado")?;
        if features
            .iter()
            .flat_map(|feature| feature.targets.iter())
            .any(|target| target.subprofile_id.as_deref() == Some(id.as_str()))
        {
            return Err("El subperfil está ligado a un target; cámbialo antes de borrarlo.".into());
        }
    }
    let mut stored = state.subprofiles.lock().map_err(|_| "estado bloqueado")?;
    let before = stored.len();
    stored.retain(|item| item.id != id);
    if stored.len() == before {
        return Err(format!("El subperfil '{id}' no existe"));
    }
    drop(stored);
    state.save()
}

// ---------------------------------------------------------------------------
// Features
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_features(state: State<'_, AppState>) -> Vec<Feature> {
    state
        .features
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default()
}

/// Asegura que cada target tenga un subperfil. Si no lo trae, crea uno vacío;
/// es la semilla del editor de AGENTS.md del target.
fn ensure_target_subprofiles(state: &AppState, feature: &mut Feature) -> Result<(), String> {
    let mut stored = state.subprofiles.lock().map_err(|_| "estado bloqueado")?;
    for target in feature.targets.iter_mut() {
        let id = target.subprofile_id.clone().unwrap_or_else(|| {
            format!(
                "sub-{}-{}",
                crate::store::sanitize_id(&feature.id),
                crate::store::sanitize_id(&target.id)
            )
        });
        if !stored.iter().any(|item| item.id == id) {
            let now = now_ms();
            stored.push(Subprofile {
                id: id.clone(),
                repo_id: target.repo_id.clone(),
                name: format!("{} · {}", feature.name, target.name),
                instructions: String::new(),
                version: 1,
                created_at: now,
                updated_at: now,
            });
        }
        target.subprofile_id = Some(id);
    }
    Ok(())
}

/// Upsert de una feature. El dominio (tipos, flujo y pasos) vive en el frontend;
/// aquí solo se valida lo mínimo y se persiste.
#[tauri::command]
pub fn save_feature(state: State<'_, AppState>, feature: Feature) -> Result<Feature, String> {
    save_feature_inner(&state, feature)
}

fn save_feature_inner(state: &AppState, feature: Feature) -> Result<Feature, String> {
    if feature.id.trim().is_empty() {
        return Err("La feature necesita un identificador".into());
    }
    if feature.name.trim().is_empty() {
        return Err("Ponle un nombre a la feature".into());
    }
    let mut feature = feature;
    crate::artifacts::validate_feature_directory(&feature, &state.data_dir)?;
    ensure_target_subprofiles(state, &mut feature)?;
    crate::artifacts::ensure_issue(&feature)?;
    {
        let mut features = state.features.lock().map_err(|_| "estado bloqueado")?;
        match features.iter_mut().find(|item| item.id == feature.id) {
            Some(existing) => *existing = feature.clone(),
            None => features.push(feature.clone()),
        }
    }
    state.save()?;
    Ok(feature)
}

fn write_feature_artifact_inner(
    state: &AppState,
    id: &str,
    name: &str,
    content: &str,
) -> Result<FeatureArtifact, String> {
    let feature = feature_of(state, id)?;
    crate::artifacts::validate_feature_directory(&feature, &state.data_dir)?;
    crate::artifacts::write(&feature, name, content)
}

/// Plan de borrado sin efectos: worktrees, ramas y motivos de protección.
#[tauri::command]
pub fn feature_delete_preview(
    state: State<'_, AppState>,
    id: String,
) -> Result<FeatureDeletePreview, String> {
    let feature = feature_of(&state, &id)?;
    crate::feature_delete::preview(&feature)
}

/// Borra de verdad una feature. Para primero sus servidores (coordinador y
/// pasos) y solo quita el registro si la limpieza terminó sin errores.
#[tauri::command]
pub async fn delete_feature(
    state: State<'_, AppState>,
    id: String,
    force_dirty: bool,
) -> Result<FeatureDeleteOutcome, String> {
    let feature = feature_of(&state, &id)?;
    runner::stop_owner(state.clone(), Owner::Feature(id.clone())).await?;
    delete_feature_inner(&state, feature, force_dirty)
}

fn delete_feature_inner(
    state: &AppState,
    feature: Feature,
    force_dirty: bool,
) -> Result<FeatureDeleteOutcome, String> {
    let outcome = crate::feature_delete::delete(&feature, force_dirty, &state.data_dir)?;
    if !outcome.feature_deleted {
        return Ok(outcome);
    }

    let previous = {
        let mut features = state.features.lock().map_err(|_| "estado bloqueado")?;
        let previous = features.clone();
        let before = features.len();
        features.retain(|item| item.id != feature.id);
        if features.len() == before {
            return Err(format!("La feature '{}' no existe", feature.id));
        }
        previous
    };
    if let Err(err) = state.save() {
        let mut features = state.features.lock().map_err(|_| "estado bloqueado")?;
        *features = previous;
        return Err(format!(
            "La feature se limpió, pero no se pudo guardar features.json: {err}"
        ));
    }
    Ok(outcome)
}

/// Crea los worktrees de la feature (metarepo y subrepos). Idempotente.
#[tauri::command]
pub fn provision_feature(
    state: State<'_, AppState>,
    id: String,
) -> Result<FeatureProvisionOutcome, String> {
    let feature = feature_of(&state, &id)?;
    crate::artifacts::validate_feature_directory(&feature, &state.data_dir)?;

    let (worktrees, warnings, errors, applied) = {
        let report = crate::features::provision(&feature)?;
        (
            report.worktrees,
            report.warnings,
            report.errors,
            report.applied,
        )
    };
    let blocked = !errors.is_empty();
    let mut feature = feature;
    if blocked {
        feature.status = "blocked".into();
    } else if feature.status == "blocked" {
        feature.status = "confirmed".into();
    }
    feature.updated_at = now_ms();
    {
        let mut features = state.features.lock().map_err(|_| "estado bloqueado")?;
        match features.iter_mut().find(|item| item.id == feature.id) {
            Some(existing) => *existing = feature.clone(),
            None => features.push(feature.clone()),
        }
    }
    state.save()?;
    Ok(FeatureProvisionOutcome {
        feature,
        worktrees,
        warnings,
        errors,
        applied,
        blocked,
    })
}

fn feature_of(state: &AppState, id: &str) -> Result<Feature, String> {
    state
        .features
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|item| item.id == id)
        .cloned()
        .ok_or_else(|| format!("La feature '{id}' no existe"))
}

/// Artefactos compartidos de la feature (`BRIEF.md`, `DECOMPOSITION.md`…).
#[tauri::command]
pub fn feature_artifacts(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<FeatureArtifact>, String> {
    let feature = feature_of(&state, &id)?;
    crate::artifacts::validate_feature_directory(&feature, &state.data_dir)?;
    Ok(crate::artifacts::list(&feature))
}

#[tauri::command]
pub fn write_feature_artifact(
    state: State<'_, AppState>,
    id: String,
    name: String,
    content: String,
) -> Result<FeatureArtifact, String> {
    write_feature_artifact_inner(&state, &id, &name, &content)
}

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

fn rollback_worktree(repo: &Option<Repo>, worktree_path: &Option<PathBuf>) {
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
    state.save()?;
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
    state.save()?;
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
    state.save()?;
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
    let previous = profiles::read_lock(&workspace_dir);
    let (mut lock, mut warnings) = profiles::freeze(&manifest, &state.profiles_root())?;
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
    profiles::write_lock(&workspace_dir, &lock)?;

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

    let (refreshed, materialized) = materialize_and_remember(&state, &refreshed, &workspace_dir)?;
    let mut outcome = outcome(refreshed, materialized);
    warnings.append(&mut outcome.warnings);
    outcome.warnings = warnings;
    state.save()?;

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
    state.save()?;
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
        let repo_path = match workspace.repo_id.as_deref().and_then(|repo_id| {
            state
                .repos
                .lock()
                .ok()
                .and_then(|repos| repos.iter().find(|repo| repo.id == repo_id).cloned())
        }) {
            Some(repo) => PathBuf::from(repo.path),
            None => git::toplevel(&path).map_err(|_| {
                format!(
                    "No se pudo localizar el repo del worktree '{}'",
                    path.display()
                )
            })?,
        };
        if path.exists() && git::is_dirty(&path) && !force.unwrap_or(false) {
            return Err(
                "El worktree tiene cambios sin commitear. Confirma el borrado forzado para eliminarlo; la rama se conservará."
                    .into(),
            );
        }
        Some((repo_path, path))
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
        if path.exists() {
            git::worktree_remove(&repo_path, &path, force.unwrap_or(false))?;
        }
        git::worktree_prune(&repo_path);
    }

    let workspace_dir = state.data_dir.join("workspaces").join(&id);
    if delete_db.unwrap_or(false) {
        if let Ok(entries) = fs::read_dir(&workspace_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("opencode.db") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        // La DB del contexto es compartida: solo se borra si no queda ningún
        // workspace ni feature enganchado a ese contexto.
        if let Some(hash) = workspace.context_hash.as_deref() {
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
            if !shared && let Ok(entries) = fs::read_dir(&context_dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("opencode.db") {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }
    }

    {
        let mut workspaces = state.workspaces.lock().map_err(|_| "estado bloqueado")?;
        workspaces.retain(|workspace| workspace.id != id);
    }
    state.save()
}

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
    let (role_lock, mut warnings) = profiles::freeze(&manifest, &state.profiles_root())?;
    let workspace_dir = ensure_workspace_dir(&state.data_dir, &workspace_id);

    // La base vive en profile.lock.json del workspace. El primer arranque la
    // siembra con el perfil; a partir de ahí los roles solo se suman.
    let mut base = profiles::read_lock(&workspace_dir).unwrap_or_else(|| role_lock.clone());
    profiles::merge_role_into_base(&mut base, &role_lock);
    profiles::write_lock(&workspace_dir, &base)?;

    let mut applied = workspace.clone();
    applied.mcp_names = base.mcps.keys().cloned().collect();
    applied.skills = base.skills.clone();
    applied.agents = base.agents.clone();
    applied.commands = base.commands.clone();
    applied.plugins = base.plugins.clone();
    applied.model = role_lock.model.clone();
    applied.models = role_lock.models.clone();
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

    let (global, global_error) = config::read_global_config();
    let global_dir = config::global_config_dir();
    let plan = config::plan_with_lock(&applied, Some(base.clone()), &global_dir, &global);
    let root = project_root(&applied);
    let hash = context::fingerprint_without_model(&root, &plan.config, &plan.agents_md);
    let context_dir = context::ensure(&state.data_dir, &hash, &root)?;
    context::migrate_db(
        &state.data_dir,
        workspace.context_hash.as_deref(),
        &context_dir,
        &mut warnings,
    );
    let materialized = config::write_plan(&applied, &workspace_dir, &context_dir, &plan)?;
    warnings.extend(materialized.warnings);
    if let Some(error) = global_error {
        warnings.push(error);
    }
    for warning in &warnings {
        eprintln!("[opentemplates] {}", warning);
    }
    remember_context(&state, &workspace_id, &hash)?;
    state.save()?;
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
fn seed_missing_base(
    state: &AppState,
    workspace: &Workspace,
    workspace_dir: &Path,
) -> Result<Vec<String>, String> {
    if profiles::read_lock(workspace_dir).is_some() {
        return Ok(Vec::new());
    }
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
        .or_else(|| workspace.profile_id.clone());
    let Some(profile_id) = profile_id else {
        return Ok(Vec::new());
    };
    let manifest = state
        .profiles
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|profile| profile.id == profile_id)
        .cloned();
    let Some(manifest) = manifest else {
        return Ok(vec![format!(
            "El perfil '{profile_id}' ya no existe; el worktree no tiene base."
        )]);
    };
    let (lock, warnings) = profiles::freeze(&manifest, &state.profiles_root())?;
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

    let workspace_dir = ensure_workspace_dir(&state.data_dir, &id);
    let mut warnings = seed_missing_base(&state, &workspace, &workspace_dir)?;
    let (hash, mut materialized) = materialize_workspace(&state, &workspace, &workspace_dir)?;
    warnings.append(&mut materialized.warnings);
    materialized.warnings = warnings;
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
    state.save()?;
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
fn context_live_refs(state: &AppState) -> Result<context_gc::LiveRefs, String> {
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

fn live_context_hashes(state: &AppState) -> Result<HashSet<String>, String> {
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
        match context_gc::remove_context(&state.data_dir, &hash) {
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

fn repair_workspace_inner(state: &AppState, id: &str) -> Result<ConfigOutcome, String> {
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
    state.save()?;
    Ok(outcome(refreshed, materialized))
}

/// Base para recrear una rama ausente: base guardada si verifica, si no la
/// rama principal del repo (`origin/<main>` preferido si hay remoto).
fn recreate_base(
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

// ---------------------------------------------------------------------------
// Recursos
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn resources(pid: Option<u32>) -> crate::resources::ResourceUsage {
    crate::resources::snapshot(pid).await
}

// ---------------------------------------------------------------------------
// Ajustes
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    let mut settings = state
        .settings
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    settings.worktrees_root = Some(state.worktrees_root().to_string_lossy().to_string());
    settings
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let root = settings
        .worktrees_root
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(expand_tilde);
    if let Some(root) = &root {
        if !root.is_absolute() {
            return Err("La raíz de worktrees debe ser una ruta absoluta".into());
        }
        fs::create_dir_all(root)
            .map_err(|e| format!("No se pudo crear {}: {e}", root.display()))?;
    }
    if !(1..=1440).contains(&settings.context_idle_minutes) {
        return Err("Los minutos de inactividad deben estar entre 1 y 1440".into());
    }
    let mut stored = settings;
    stored.version = crate::store::STORE_VERSION;
    stored.worktrees_root = root.map(|root| root.to_string_lossy().to_string());
    {
        let mut current = state.settings.lock().map_err(|_| "estado bloqueado")?;
        *current = stored.clone();
    }
    state.save()?;
    Ok(stored)
}

// ---------------------------------------------------------------------------
// Ficheros de sesión
// ---------------------------------------------------------------------------

/// Tope de escritura y lectura: un export con muchas herramientas crece, pero
/// no debe permitir cargar ni volcar un fichero arbitrario en memoria.
const SESSION_FILE_MAX_BYTES: u64 = 32 * 1024 * 1024;

/// Ticket devuelto al abrir el diálogo nativo. La ruta es la canónica y el
/// token solo autoriza una operación sobre esa ruta exacta.
#[derive(Debug, serde::Serialize)]
pub struct SessionFileTicket {
    path: String,
    token: String,
}

/// Formato de exportación que el diálogo nativo debe ofrecer al guardar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionFileFormat {
    Json,
    Markdown,
}

impl SessionFileFormat {
    fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw {
            None | Some("json") => Ok(Self::Json),
            Some("markdown") => Ok(Self::Markdown),
            Some(other) => Err(format!("Formato de sesión desconocido: {other}")),
        }
    }
}

fn session_file_extension_ok(path: &Path, mode: SessionFileMode) -> bool {
    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    match mode {
        SessionFileMode::Read => ext.eq_ignore_ascii_case("json"),
        SessionFileMode::Write => {
            ext.eq_ignore_ascii_case("json") || ext.eq_ignore_ascii_case("md")
        }
    }
}

fn reject_symlink(path: &Path) -> Result<(), String> {
    if fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
    {
        return Err("No se permiten enlaces simbólicos para los ficheros de sesión".into());
    }
    Ok(())
}

/// Valida la ruta cruda y devuelve la ruta canónica que se usará de verdad.
///
/// Se exige ruta absoluta, extensión `.json` (o `.md` al exportar) y ningún componente `..`. Para
/// lectura se resuelve el fichero completo (que debe existir y no ser un
/// enlace simbólico); para escritura se resuelve la carpeta padre y se une el
/// nombre, de modo que la ruta devuelta no pueda salirse de esa carpeta.
fn resolve_session_file(raw: &str, mode: SessionFileMode) -> Result<PathBuf, String> {
    if raw.trim().is_empty() {
        return Err("La ruta del archivo está vacía".into());
    }
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err("La ruta del archivo debe ser absoluta".into());
    }
    if path
        .components()
        .any(|component| component == Component::ParentDir)
    {
        return Err("La ruta del archivo no puede contener '..'".into());
    }
    if !session_file_extension_ok(&path, mode) {
        return Err(match mode {
            SessionFileMode::Read => "El archivo debe tener extensión .json".into(),
            SessionFileMode::Write => "El archivo debe tener extensión .json o .md".into(),
        });
    }

    match mode {
        SessionFileMode::Read => {
            let metadata = fs::symlink_metadata(&path)
                .map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
            reject_symlink(&path)?;
            if !metadata.file_type().is_file() {
                return Err("El archivo de sesión no es un fichero regular".into());
            }
            fs::canonicalize(&path)
                .map_err(|e| format!("No se pudo resolver {}: {e}", path.display()))
        }
        SessionFileMode::Write => {
            let parent = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .ok_or_else(|| format!("La ruta {} no tiene carpeta padre", path.display()))?;
            let name = path
                .file_name()
                .ok_or_else(|| format!("La ruta {} no tiene nombre de archivo", path.display()))?;
            let canonical_parent = fs::canonicalize(parent)
                .map_err(|e| format!("No se pudo resolver {}: {e}", parent.display()))?;
            let target = canonical_parent.join(name);
            match fs::symlink_metadata(&target) {
                Ok(metadata) => {
                    if metadata.file_type().is_symlink() {
                        return Err(
                            "No se permiten enlaces simbólicos para los ficheros de sesión".into(),
                        );
                    }
                    if !metadata.file_type().is_file() {
                        return Err("El archivo de sesión no es un fichero regular".into());
                    }
                    fs::canonicalize(&target)
                        .map_err(|e| format!("No se pudo resolver {}: {e}", target.display()))
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(target),
                Err(err) => Err(format!("No se pudo leer {}: {err}", target.display())),
            }
        }
    }
}

/// Abre el diálogo nativo desde Rust y emite el ticket de un solo uso. El
/// webview nunca elige la ruta: solo recibe la que el usuario confirmó.
#[tauri::command]
pub async fn begin_session_file(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: String,
    suggested_name: Option<String>,
    format: Option<String>,
) -> Result<Option<SessionFileTicket>, String> {
    let mode = SessionFileMode::parse(&mode)
        .ok_or_else(|| "Modo de fichero de sesión desconocido".to_string())?;
    let format = SessionFileFormat::parse(format.as_deref())?;

    let (filter_name, extensions, title) = match (mode, format) {
        (SessionFileMode::Read, _) => ("Sesión de OpenTemplates", vec!["json"], "Importar sesión"),
        (SessionFileMode::Write, SessionFileFormat::Json) => {
            ("Sesión de OpenTemplates", vec!["json"], "Exportar sesión")
        }
        (SessionFileMode::Write, SessionFileFormat::Markdown) => {
            ("Markdown", vec!["md"], "Exportar sesión como Markdown")
        }
    };
    let builder = app.dialog().file().add_filter(filter_name, &extensions);
    let builder = match mode {
        SessionFileMode::Read => builder.set_title(title),
        SessionFileMode::Write => {
            let builder = builder.set_title(title);
            let suggested = suggested_name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .and_then(|name| Path::new(name).file_name())
                .map(|name| name.to_string_lossy().into_owned());
            match suggested {
                Some(name) => builder.set_file_name(name),
                None => builder,
            }
        }
    };

    let picked = match mode {
        SessionFileMode::Read => builder.blocking_pick_file(),
        SessionFileMode::Write => builder.blocking_save_file(),
    };
    let Some(picked) = picked else {
        return Ok(None);
    };
    let picked = picked
        .into_path()
        .map_err(|e| format!("Ruta no válida: {e}"))?;
    let raw = picked.to_string_lossy();
    let path = resolve_session_file(&raw, mode)?;
    let token = state.issue_session_ticket(mode, path.clone())?;
    Ok(Some(SessionFileTicket {
        path: path.to_string_lossy().into_owned(),
        token,
    }))
}

fn write_session_file(
    state: &AppState,
    path: &str,
    contents: &str,
    overwrite: bool,
    token: &str,
) -> Result<bool, String> {
    if contents.len() as u64 > SESSION_FILE_MAX_BYTES {
        return Err(format!(
            "El archivo supera el máximo de {} MiB",
            SESSION_FILE_MAX_BYTES / (1024 * 1024)
        ));
    }
    let resolved = resolve_session_file(path, SessionFileMode::Write)?;
    state.consume_session_ticket(token, SessionFileMode::Write, &resolved)?;
    if resolved.exists() && !overwrite {
        return Ok(false);
    }
    fs::write(&resolved, contents)
        .map_err(|e| format!("No se pudo escribir {}: {e}", resolved.display()))?;
    Ok(true)
}

fn read_session_file(state: &AppState, path: &str, token: &str) -> Result<String, String> {
    let resolved = resolve_session_file(path, SessionFileMode::Read)?;
    state.consume_session_ticket(token, SessionFileMode::Read, &resolved)?;
    let metadata = fs::metadata(&resolved)
        .map_err(|e| format!("No se pudo leer {}: {e}", resolved.display()))?;
    if metadata.len() > SESSION_FILE_MAX_BYTES {
        return Err(format!(
            "El archivo supera el máximo de {} MiB",
            SESSION_FILE_MAX_BYTES / (1024 * 1024)
        ));
    }
    fs::read_to_string(&resolved)
        .map_err(|e| format!("No se pudo leer {}: {e}", resolved.display()))
}

/// Escribe un export de sesión. Devuelve `false` si el fichero ya existe y no
/// se pidió sobrescribir: el frontend pregunta y reintenta con una nueva
/// elección en el diálogo (y por tanto un nuevo token).
#[tauri::command]
pub fn write_text_file(
    state: State<'_, AppState>,
    path: String,
    contents: String,
    overwrite: bool,
    token: String,
) -> Result<bool, String> {
    write_session_file(&state, &path, &contents, overwrite, &token)
}

/// Lee un export de sesión. La ruta y el token deben ser los que emitió Rust
/// al abrir el diálogo nativo.
#[tauri::command]
pub fn read_text_file(
    state: State<'_, AppState>,
    path: String,
    token: String,
) -> Result<String, String> {
    read_session_file(&state, &path, &token)
}

/// Comprueba la URL del preview desde Rust, sin CORS ni DOM del webview.
#[tauri::command]
pub fn preview_probe(url: String) -> PreviewProbe {
    preview::probe(&url)
}

/// Abre una URL http(s) en el navegador externo del sistema.
#[tauri::command]
pub fn open_external(url: String) -> Result<(), String> {
    preview::open_external(&url)
}

/// Arranca el proxy propio del preview para el selector de elemento.
///
/// Solo invocable por el webview de la app (no hay capability remota). Replica
/// el patrón `SessionFileTicket`: ticket de activación de un solo uso emitido
/// por Rust tras acción explícita, consumido atómicamente, ligado al origen
/// upstream validado; luego token de sesión obligatorio en el listener.
#[tauri::command]
pub fn preview_proxy_start(
    state: State<'_, AppState>,
    url: String,
    app_origin: String,
) -> Result<PreviewProxySession, String> {
    // Validar upstream antes de emitir nada.
    let upstream = preview::parse_target(&url)?;
    preview::validate_preview_host(&upstream.host)?;
    let origin_key = preview_proxy::canonical_origin(&upstream);

    // Ticket de activación de un solo uso + TTL, como `issue_session_ticket`.
    let now = std::time::SystemTime::now();
    let ticket = preview_proxy::PreviewProxyTicket {
        origin: origin_key.clone(),
        expires_at: now + preview_proxy::PREVIEW_TICKET_TTL,
    };
    let ticket_token = uuid::Uuid::new_v4().simple().to_string();
    {
        let mut tickets = state
            .preview_tickets
            .lock()
            .map_err(|_| "estado bloqueado".to_string())?;
        tickets.retain(|_, t| t.expires_at > now);
        tickets.insert(ticket_token.clone(), ticket);
    }
    // Consumir siempre el ticket emitido; no se expone ni se reutiliza.
    {
        let mut tickets = state
            .preview_tickets
            .lock()
            .map_err(|_| "estado bloqueado".to_string())?;
        let stored = tickets.remove(&ticket_token).ok_or("Ticket no válido")?;
        if stored.expires_at <= now || stored.origin != origin_key {
            return Err("Ticket no válido o caducado".to_string());
        }
    }

    let proxy = preview_proxy::start_proxy(&url, &app_origin)?;
    let session = proxy.session();
    let token = session.token.clone();
    state
        .preview_proxies
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .insert(token, proxy);
    Ok(session)
}

/// Para el proxy de preview, cierra el listener y limpia. Idempotente.
#[tauri::command]
pub fn preview_proxy_stop(state: State<'_, AppState>, token: String) -> Result<(), String> {
    let proxy = state
        .preview_proxies
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .remove(&token);
    if let Some(proxy) = proxy {
        proxy.stop();
    }
    Ok(())
}

/// Estado del árbol de trabajo para el panel de commit (salida cruda de git).
#[tauri::command]
pub fn git_status(project_path: String) -> Result<GitStatusOutput, String> {
    git::status(Path::new(&project_path))
}

/// Prepara ficheros concretos y devuelve el estado ya actualizado.
#[tauri::command]
pub fn git_stage(project_path: String, paths: Vec<String>) -> Result<GitStatusOutput, String> {
    let repo = Path::new(&project_path);
    git::stage(repo, &paths)?;
    git::status(repo)
}

/// Quita ficheros del índice y devuelve el estado ya actualizado.
#[tauri::command]
pub fn git_unstage(project_path: String, paths: Vec<String>) -> Result<GitStatusOutput, String> {
    let repo = Path::new(&project_path);
    git::unstage(repo, &paths)?;
    git::status(repo)
}

/// Diff unificado; `staged` decide entre el índice y el árbol de trabajo.
#[tauri::command]
pub fn git_diff(project_path: String, staged: bool) -> Result<String, String> {
    git::diff(Path::new(&project_path), staged)
}

/// Aplica los cambios del worktree de una corrida sobre el workspace.
#[tauri::command]
pub fn git_merge_worktree(
    destination: String,
    source: String,
    base: Option<String>,
) -> Result<GitMergeResult, String> {
    git::merge_worktree(Path::new(&destination), Path::new(&source), base.as_deref())
}

#[tauri::command]
pub fn git_commit(project_path: String, message: String) -> Result<GitCommitResult, String> {
    git::commit(Path::new(&project_path), &message)
}

#[tauri::command]
pub fn git_push(
    project_path: String,
    branch: String,
    set_upstream: bool,
) -> Result<GitPushResult, String> {
    git::push(Path::new(&project_path), &branch, set_upstream)
}

#[tauri::command]
pub fn git_commits(
    project_path: String,
    base: String,
    limit: Option<usize>,
) -> Result<Vec<GitCommitSummary>, String> {
    git::commits(Path::new(&project_path), &base, limit)
}

#[tauri::command]
pub fn gh_status() -> GhStatus {
    crate::gh::status()
}

#[tauri::command]
pub fn gh_pr_view(project_path: String) -> Result<Option<PullRequestInfo>, String> {
    crate::gh::pr_view(Path::new(&project_path))
}

#[tauri::command]
pub fn gh_pr_checks(project_path: String) -> Result<Vec<PullRequestCheck>, String> {
    crate::gh::pr_checks(Path::new(&project_path))
}

#[tauri::command]
pub fn gh_pr_create(input: CreatePullRequestInput) -> Result<String, String> {
    crate::gh::pr_create(&input)
}

#[tauri::command]
pub fn gh_issue_list(
    project_path: String,
    search: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<GitHubIssue>, String> {
    crate::gh::issue_list(Path::new(&project_path), search.as_deref(), limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "opentemplates-sesion-{label}-{}",
            uuid::Uuid::new_v4()
        ))
    }

    fn session_state(label: &str) -> AppState {
        AppState::load(temp_dir(label))
    }

    #[test]
    fn merge_role_keeps_the_worktree_base_and_adds_agents() {
        use crate::model::{AgentFilter, AssetRef, ProfileLock, SkillRef};
        use std::collections::BTreeMap;

        let mut base = ProfileLock {
            skills: vec![SkillRef {
                id: "testing".into(),
                path: "/base/skills/testing".into(),
            }],
            mcps: BTreeMap::from([(
                "postgres".to_string(),
                serde_json::json!({ "type": "remote", "url": "https://base" }),
            )]),
            agents: vec![AssetRef {
                id: "planner".into(),
                path: "/base/agents/planner.md".into(),
                source: "global".into(),
            }],
            agents_md: Some("base del worktree".into()),
            ..ProfileLock::default()
        };
        let role = ProfileLock {
            skills: vec![SkillRef {
                id: "otra".into(),
                path: "/rol/skills/otra".into(),
            }],
            mcps: BTreeMap::from([("redis".to_string(), serde_json::json!({}))]),
            agents: vec![AssetRef {
                id: "backend".into(),
                path: "/rol/agents/backend.md".into(),
                source: "profile".into(),
            }],
            agent_filters: BTreeMap::from([(
                "backend".to_string(),
                AgentFilter {
                    skills: Some(vec!["testing".into()]),
                    mcps: Some(vec!["postgres".into()]),
                },
            )]),
            ..ProfileLock::default()
        };

        profiles::merge_role_into_base(&mut base, &role);

        assert_eq!(base.skills.len(), 1, "la base no cambia");
        assert_eq!(base.skills[0].id, "testing");
        assert_eq!(
            base.mcps.keys().cloned().collect::<Vec<_>>(),
            vec!["postgres"]
        );
        assert_eq!(base.agents.len(), 2, "los agentes del rol se suman");
        assert!(base.agents.iter().any(|agent| agent.id == "backend"));
        assert!(base.agent_filters.contains_key("backend"));
        assert_eq!(base.agents_md.as_deref(), Some("base del worktree"));
    }

    /// Emite un ticket igual que lo haría el diálogo nativo, pero sin abrirlo.
    fn issue(state: &AppState, mode: SessionFileMode, raw: &str) -> (String, String) {
        let canonical = resolve_session_file(raw, mode).unwrap();
        let token = state.issue_session_ticket(mode, canonical.clone()).unwrap();
        (canonical.to_string_lossy().into_owned(), token)
    }

    #[test]
    fn escribe_y_lee_un_json_con_ticket() {
        let dir = temp_dir("escribe");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sesion.json");
        let raw = path.to_string_lossy().into_owned();
        let contents = "{\"hola\":\"mundo\"}\n".to_string();
        let state = session_state("escribe");

        let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
        assert_eq!(
            write_session_file(&state, &write_path, &contents, false, &write_token),
            Ok(true)
        );

        let (read_path, read_token) = issue(&state, SessionFileMode::Read, &raw);
        assert_eq!(
            read_session_file(&state, &read_path, &read_token),
            Ok(contents)
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_sobrescribe_sin_permiso_y_el_token_es_de_un_solo_uso() {
        let dir = temp_dir("sobrescribe");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sesion.json");
        fs::write(&path, "previo").unwrap();
        let raw = path.to_string_lossy().into_owned();
        let state = session_state("sobrescribe");

        let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
        assert_eq!(
            write_session_file(&state, &write_path, "nuevo", false, &write_token),
            Ok(false)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "previo");
        // El token ya se consumió, incluso sin haber escrito.
        assert!(write_session_file(&state, &write_path, "nuevo", true, &write_token).is_err());

        let (retry_path, retry_token) = issue(&state, SessionFileMode::Write, &raw);
        assert_eq!(
            write_session_file(&state, &retry_path, "nuevo", true, &retry_token),
            Ok(true)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "nuevo");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn escribe_markdown_con_ticket_pero_no_lo_acepta_como_import() {
        let dir = temp_dir("markdown");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sesion.md");
        let raw = path.to_string_lossy().into_owned();
        let state = session_state("markdown");

        let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
        assert_eq!(
            write_session_file(&state, &write_path, "# Sesión\n", false, &write_token),
            Ok(true)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Sesión\n");
        assert!(resolve_session_file(&raw, SessionFileMode::Read).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn acepta_los_formatos_de_export_conocidos() {
        assert_eq!(SessionFileFormat::parse(None), Ok(SessionFileFormat::Json));
        assert_eq!(
            SessionFileFormat::parse(Some("json")),
            Ok(SessionFileFormat::Json)
        );
        assert_eq!(
            SessionFileFormat::parse(Some("markdown")),
            Ok(SessionFileFormat::Markdown)
        );
        assert!(SessionFileFormat::parse(Some("pdf")).is_err());
    }

    #[test]
    fn rechaza_extensiones_que_no_son_json() {
        let dir = temp_dir("extension");
        fs::create_dir_all(&dir).unwrap();
        let state = session_state("extension");
        let raw = dir.join("sesion.txt").to_string_lossy().into_owned();

        assert!(resolve_session_file(&raw, SessionFileMode::Write).is_err());
        assert!(resolve_session_file(&raw, SessionFileMode::Read).is_err());
        let markdown = dir.join("sesion.md").to_string_lossy().into_owned();
        assert!(resolve_session_file(&markdown, SessionFileMode::Write).is_ok());
        assert!(resolve_session_file(&markdown, SessionFileMode::Read).is_err());
        assert!(write_session_file(&state, &raw, "{}", false, "token").is_err());
        assert!(read_session_file(&state, &raw, "token").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rechaza_token_ausente_invalido_o_de_otra_operacion() {
        let dir = temp_dir("token");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sesion.json");
        let raw = path.to_string_lossy().into_owned();
        let state = session_state("token");

        // Sin token o con uno inventado no se escribe nada.
        assert!(write_session_file(&state, &raw, "{}", false, "").is_err());
        assert!(write_session_file(&state, &raw, "{}", false, "inventado").is_err());
        assert!(!path.exists());

        // Un token de lectura no sirve para escribir.
        fs::write(&path, "{}").unwrap();
        let (_, read_token) = issue(&state, SessionFileMode::Read, &raw);
        assert!(write_session_file(&state, &raw, "{}", true, &read_token).is_err());

        // Escritura correcta y lectura posterior con el token de escritura.
        let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
        assert_eq!(
            write_session_file(&state, &write_path, "{}", true, &write_token),
            Ok(true)
        );
        assert!(read_session_file(&state, &write_path, &write_token).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rechaza_rutas_fuera_de_la_raiz_autorizada() {
        let dir = temp_dir("fuera");
        let root = dir.join("root");
        fs::create_dir_all(&root).unwrap();
        let state = session_state("fuera");
        let allowed = root.join("permitido.json");
        let (_, token) = issue(&state, SessionFileMode::Write, &allowed.to_string_lossy());

        // Otra ruta con el mismo token.
        let other = root.join("otro.json").to_string_lossy().into_owned();
        assert!(write_session_file(&state, &other, "{}", false, &token).is_err());
        assert!(!root.join("otro.json").exists());

        // Intento de salir con `..`, aunque el fichero quede junto a la raíz.
        let escape = root.join("../fuera.json").to_string_lossy().into_owned();
        assert!(write_session_file(&state, &escape, "{}", false, "token").is_err());
        assert!(resolve_session_file(&escape, SessionFileMode::Write).is_err());
        assert!(!dir.join("fuera.json").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rechaza_ficheros_que_superan_el_tope() {
        let dir = temp_dir("tamano");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("grande.json");
        fs::File::create(&path)
            .unwrap()
            .set_len(SESSION_FILE_MAX_BYTES + 1)
            .unwrap();
        let raw = path.to_string_lossy().into_owned();
        let state = session_state("tamano");

        let (read_path, token) = issue(&state, SessionFileMode::Read, &raw);
        let err = read_session_file(&state, &read_path, &token).unwrap_err();
        assert!(err.contains("máximo"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn lee_extension_en_mayusculas() {
        let dir = temp_dir("mayusculas");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sesion.JSON");
        let raw = path.to_string_lossy().into_owned();
        let state = session_state("mayusculas");

        let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
        assert_eq!(
            write_session_file(&state, &write_path, "{}", false, &write_token),
            Ok(true)
        );
        let (read_path, read_token) = issue(&state, SessionFileMode::Read, &raw);
        assert_eq!(
            read_session_file(&state, &read_path, &read_token),
            Ok("{}".to_string())
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rechaza_enlaces_simbolicos() {
        use std::os::unix::fs::symlink;

        let dir = temp_dir("symlink");
        let real = dir.join("real");
        fs::create_dir_all(&real).unwrap();
        let outside = dir.join("fuera.json");
        fs::write(&outside, "{}").unwrap();
        let link = real.join("enlace.json");
        symlink(&outside, &link).unwrap();

        assert!(resolve_session_file(&link.to_string_lossy(), SessionFileMode::Read).is_err());
        assert!(resolve_session_file(&link.to_string_lossy(), SessionFileMode::Write).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn feature_record(data_dir: &Path) -> Feature {
        use crate::model::FeatureRoot;

        Feature {
            id: "feat-borrar".into(),
            name: "Borrar".into(),
            kind: "feature".into(),
            flow: "standard".into(),
            status: "confirmed".into(),
            brief: "demo".into(),
            instructions: String::new(),
            global_instructions: String::new(),
            issue: None,
            directory: data_dir
                .join("features/feat-borrar")
                .to_string_lossy()
                .to_string(),
            root: Some(FeatureRoot {
                repo_id: None,
                name: "Repo".into(),
                repo_path: data_dir.join("repo").to_string_lossy().to_string(),
                base_branch: "main".into(),
                branch: "feature/demo".into(),
                relative_path: "meta".into(),
                bootstrap: Vec::new(),
                instructions: String::new(),
            }),
            targets: Vec::new(),
            steps: Vec::new(),
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn save_feature_y_artefactos_rechazan_carpeta_externa() {
        let data_dir = temp_dir("feature-directory");
        fs::create_dir_all(&data_dir).unwrap();
        let state = AppState::load(data_dir.clone());
        let feature = feature_record(&data_dir);

        let saved = save_feature_inner(&state, feature.clone()).unwrap();
        assert_eq!(saved.id, "feat-borrar");

        let mut external = feature.clone();
        external.id = "feat-externa".into();
        external.directory = temp_dir("feature-fuera").to_string_lossy().to_string();
        let err = save_feature_inner(&state, external.clone()).unwrap_err();
        assert!(err.contains("carpeta de la feature"), "{err}");
        assert!(!Path::new(&external.directory).exists());

        // Aunque un registro legado apunte fuera, escribir el artefacto falla.
        state.features.lock().unwrap().push(external.clone());
        let err = write_feature_artifact_inner(&state, &external.id, "BRIEF.md", "x").unwrap_err();
        assert!(err.contains("carpeta de la feature"), "{err}");
        assert!(!Path::new(&external.directory).exists());

        write_feature_artifact_inner(&state, "feat-borrar", "BRIEF.md", "hola").unwrap();
        assert_eq!(
            fs::read_to_string(data_dir.join("features/feat-borrar/BRIEF.md")).unwrap(),
            "hola"
        );

        fs::remove_dir_all(&data_dir).ok();
    }

    #[test]
    fn el_registro_se_queda_si_falla_la_limpieza_y_se_va_al_reintentar() {
        let data_dir = temp_dir("borrar-feature");
        fs::create_dir_all(&data_dir).unwrap();
        let state = AppState::load(data_dir.clone());
        let feature = feature_record(&data_dir);
        // Carpeta existente pero no registrada como worktree: limpieza fallida.
        fs::create_dir_all(Path::new(&feature.directory).join("meta")).unwrap();
        state.features.lock().unwrap().push(feature.clone());

        let failed = delete_feature_inner(&state, feature.clone(), false).unwrap();
        assert!(!failed.feature_deleted);
        assert_eq!(state.features.lock().unwrap().len(), 1);

        fs::remove_dir_all(Path::new(&feature.directory).join("meta")).unwrap();
        let retried = delete_feature_inner(&state, feature, false).unwrap();
        assert!(retried.feature_deleted, "{:?}", retried.errors);
        assert!(state.features.lock().unwrap().is_empty());
        assert!(!Path::new(&data_dir.join("features/feat-borrar")).exists());

        fs::remove_dir_all(&data_dir).ok();
    }

    // --- Reparación de workspaces `worktree` en estado `missing` ---

    fn run_git(dir: &Path, args: &[&str]) {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn git_out(dir: &Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    /// Repo git temporal + workspace `worktree` cuyo `worktreePath` (`target`)
    /// aún no existe. Devuelve `(state, repo, target, root)`.
    fn worktree_repair_state(label: &str, branch: &str) -> (AppState, PathBuf, PathBuf, PathBuf) {
        let root = temp_dir(label);
        let repo = root.join("repo");
        fs::create_dir_all(&repo).unwrap();
        run_git(&repo, &["init", "-q"]);
        run_git(&repo, &["config", "user.name", "test"]);
        run_git(&repo, &["config", "user.email", "test@example.com"]);
        fs::write(repo.join("readme.md"), "hola\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-q", "-m", "init"]);
        let canonical_repo = repo.canonicalize().unwrap();

        let data_dir = root.join("data");
        let state = AppState::load(data_dir);
        let repo_id = "repo-1".to_string();
        state.repos.lock().unwrap().push(Repo {
            id: repo_id.clone(),
            name: "Repo".into(),
            path: canonical_repo.to_string_lossy().to_string(),
            remote: None,
            provider: "none".into(),
            main_branch: git::main_branch(&canonical_repo),
            profile_id: None,
            bootstrap: Vec::new(),
            created_at: 0,
            updated_at: 0,
        });

        let target = root.join("worktrees").join("feature");
        let target_str = target.to_string_lossy().to_string();
        state.workspaces.lock().unwrap().push(Workspace {
            id: "wt1".into(),
            name: "Feature".into(),
            repo_id: Some(repo_id),
            project_path: target_str.clone(),
            mode: WorkspaceMode::Worktree,
            branch: Some(branch.to_string()),
            worktree_path: Some(target_str),
            base_branch: None,
            ..Workspace::default()
        });

        (state, canonical_repo, target, root)
    }

    #[test]
    fn repair_worktree_monta_sobre_rama_existente() {
        let (state, repo, target, root) = worktree_repair_state("repair-existente", "feature");
        run_git(&repo, &["branch", "feature"]);
        // Commit adicional en la rama principal: la rama `feature` no debe moverse.
        fs::write(repo.join("otro.txt"), "x\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-q", "-m", "más"]);
        let feature_before = git_out(&repo, &["rev-parse", "feature"]);
        let main_before = git_out(&repo, &["rev-parse", "HEAD"]);

        let outcome = repair_workspace_inner(&state, "wt1").unwrap();

        assert!(target.is_dir(), "el worktree debe recrearse");
        assert!(target.join("readme.md").is_file());
        assert!(
            !target.join("otro.txt").exists(),
            "montar sobre la rama no la actualiza ni la resetea"
        );
        assert_eq!(git::current_branch(&target).as_deref(), Some("feature"));
        assert_eq!(git_out(&repo, &["rev-parse", "feature"]), feature_before);
        assert_eq!(
            git_out(&repo, &["rev-parse", "HEAD"]),
            main_before,
            "la rama principal no se toca"
        );
        assert_eq!(outcome.workspace.branch.as_deref(), Some("feature"));
        assert_eq!(
            outcome.workspace.worktree_path.as_deref(),
            Some(target.to_string_lossy().as_ref())
        );
        assert!(
            outcome.workspace.context_hash.is_some(),
            "contextHash actualizado"
        );
        assert!(!outcome.workspace.missing);
        // Persistido en disco.
        let stored = state.workspaces.lock().unwrap()[0].clone();
        assert!(stored.context_hash.is_some());
        assert_eq!(stored.project_path, target.to_string_lossy());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn repair_worktree_recrea_rama_ausente_desde_la_rama_principal() {
        let (state, repo, target, root) = worktree_repair_state("repair-ausente", "feature");
        // No existe la rama `feature`.
        assert!(!git::local_branch_exists(&repo, "feature"));
        let main_tip = git_out(&repo, &["rev-parse", "HEAD"]);

        let outcome = repair_workspace_inner(&state, "wt1").unwrap();

        assert!(target.is_dir(), "el worktree debe recrearse");
        assert!(
            git::local_branch_exists(&repo, "feature"),
            "la rama se recrea"
        );
        assert_eq!(
            git_out(&repo, &["rev-parse", "feature"]),
            main_tip,
            "la rama se recrea desde la rama principal"
        );
        assert_eq!(git::current_branch(&target).as_deref(), Some("feature"));
        assert!(outcome.workspace.context_hash.is_some());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn repair_worktree_recrea_rama_ausente_desde_base_guardada() {
        let (state, repo, target, root) = worktree_repair_state("repair-base", "feature");
        // Rama base guardada `release`, distinta de la principal.
        run_git(&repo, &["branch", "release"]);
        let release_tip = git_out(&repo, &["rev-parse", "release"]);
        fs::write(repo.join("otro.txt"), "x\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-q", "-m", "más"]);
        // La rama `feature` no existe; la base guardada sí.
        state.workspaces.lock().unwrap()[0].base_branch = Some("release".into());

        repair_workspace_inner(&state, "wt1").unwrap();

        assert_eq!(
            git_out(&repo, &["rev-parse", "feature"]),
            release_tip,
            "la rama se recrea desde la base guardada"
        );
        assert!(target.is_dir());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn repair_worktree_falla_si_la_ruta_esta_ocupada_y_no_toca_nada() {
        let (state, repo, target, root) = worktree_repair_state("repair-ocupada", "feature");
        // Carpeta existente con contenido en la ruta destino.
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("importante.txt"), "no borrar\n").unwrap();

        let err = repair_workspace_inner(&state, "wt1").unwrap_err();

        assert!(err.contains("ocupada") || err.contains("existe"), "{err}");
        assert_eq!(
            fs::read_to_string(target.join("importante.txt")).unwrap(),
            "no borrar\n",
            "no se toca una carpeta existente con contenido"
        );
        assert!(!target.join("readme.md").exists());
        assert!(
            !git::local_branch_exists(&repo, "feature"),
            "no se crea rama si la ruta está ocupada"
        );
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn repair_worktree_recrea_con_entrada_git_obsoleta_sin_borrar_rama() {
        let (state, repo, target, root) = worktree_repair_state("repair-stale", "feature");
        // Worktree creado por git y luego borrado a mano: entrada obsoleta.
        run_git(
            &repo,
            &[
                "worktree",
                "add",
                "-b",
                "feature",
                target.to_string_lossy().as_ref(),
                "HEAD",
            ],
        );
        fs::remove_dir_all(&target).unwrap();
        assert!(!target.exists());
        assert!(git::local_branch_exists(&repo, "feature"));

        let outcome = repair_workspace_inner(&state, "wt1").unwrap();

        assert!(
            target.is_dir(),
            "el worktree se recrea sobre la entrada obsoleta"
        );
        assert_eq!(git::current_branch(&target).as_deref(), Some("feature"));
        assert!(
            git::local_branch_exists(&repo, "feature"),
            "no se borra la rama"
        );
        assert!(outcome.workspace.context_hash.is_some());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn repair_worktree_rechaza_adhoc_y_principal() {
        for mode in [WorkspaceMode::Adhoc, WorkspaceMode::Principal] {
            let (state, _repo, _target, root) = worktree_repair_state("repair-modo", "feature");
            state.workspaces.lock().unwrap()[0].mode = mode;
            let err = repair_workspace_inner(&state, "wt1").unwrap_err();
            assert!(err.contains("worktree"), "{err}");
            fs::remove_dir_all(&root).ok();
        }
    }

    #[test]
    fn repair_worktree_error_si_el_repo_no_existe() {
        let (state, _repo, _target, root) = worktree_repair_state("repair-repo", "feature");
        state.workspaces.lock().unwrap()[0].repo_id = Some("no-existe".into());
        let err = repair_workspace_inner(&state, "wt1").unwrap_err();
        assert!(err.contains("no existe"), "{err}");

        // Carpeta del repo borrada del disco.
        let (state2, repo, _target, root2) = worktree_repair_state("repair-repo-disco", "feature");
        fs::remove_dir_all(&repo).unwrap();
        let err2 = repair_workspace_inner(&state2, "wt1").unwrap_err();
        assert!(err2.contains("no existe"), "{err2}");

        fs::remove_dir_all(&root).ok();
        fs::remove_dir_all(&root2).ok();
    }

    #[test]
    fn repair_worktree_error_si_falta_la_rama() {
        let (state, _repo, _target, root) = worktree_repair_state("repair-sin-rama", "feature");
        state.workspaces.lock().unwrap()[0].branch = None;
        let err = repair_workspace_inner(&state, "wt1").unwrap_err();
        assert!(err.to_lowercase().contains("rama"), "{err}");
        fs::remove_dir_all(&root).ok();
    }
}
