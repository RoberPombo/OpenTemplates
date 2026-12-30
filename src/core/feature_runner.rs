//! Runner de la feature: un contexto y un servidor por worktree. El coordinador
//! y los pasos que viven en la raíz comparten la base de la raíz; cada target
//! tiene la suya. Los perfiles de los pasos solo añaden agentes, modelo y
//! filtros, así que no abren servidores nuevos.
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::config;
use crate::core::context;
use crate::core::model::{
    Feature, FeatureProfileStatus, FeatureRunnerInfo, FeatureStep, ProfileLock, ProfileManifest,
    Subprofile, Workspace, WorkspaceMode,
};
use crate::core::profiles;
use crate::core::runner::{self, Owner};
use crate::core::server;
use crate::core::state::AppState;

async fn blocking<T, F>(label: &str, task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|error| format!("No se pudo completar {label}: {error}"))?
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn feature_of(state: &AppState, id: &str) -> Result<Feature, String> {
    state
        .features
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|feature| feature.id == id)
        .cloned()
        .ok_or_else(|| format!("La feature '{id}' no existe"))
}

/// Carpeta de trabajo del coordinador: el worktree de la raíz si existe; si no,
/// la carpeta de la feature (repos sueltos).
pub fn coordinator_directory(feature: &Feature) -> PathBuf {
    match &feature.root {
        Some(root) => Path::new(&feature.directory).join(&root.relative_path),
        None => PathBuf::from(&feature.directory),
    }
}

/// Raíz estable para la huella: la carpeta del worktree. Cada worktree tiene su
/// contexto y sus instrucciones; los pasos del mismo worktree lo comparten.
fn fingerprint_root(_feature: &Feature, directory: &Path) -> String {
    fs::canonicalize(directory)
        .unwrap_or_else(|_| directory.to_path_buf())
        .to_string_lossy()
        .to_string()
}

/// Directorio interno del runner: lock de perfil separado de los artefactos y
/// de los worktrees de la feature.
fn runner_state_dir(data_dir: &Path, feature_id: &str) -> PathBuf {
    data_dir.join("features").join(feature_id).join(".runner")
}

fn sanitize_step_id(step_id: &str) -> String {
    let mut safe = String::new();
    let mut dash = false;
    for ch in step_id.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            safe.push(ch);
            dash = false;
        } else if !dash {
            safe.push('-');
            dash = true;
        }
    }
    let trimmed = safe.trim_matches('-');
    if trimmed.is_empty() {
        "step".into()
    } else {
        trimmed.chars().take(96).collect()
    }
}

/// Base congelada de un worktree: la raíz de la feature o la de un target. Los
/// pasos del mismo target comparten este directorio y, por tanto, el servidor.
fn target_state_dir(data_dir: &Path, feature_id: &str, target_id: Option<&str>) -> PathBuf {
    match target_id {
        Some(id) => runner_state_dir(data_dir, feature_id)
            .join("targets")
            .join(sanitize_step_id(id)),
        None => runner_state_dir(data_dir, feature_id),
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunnerState {
    context_hash: String,
}

fn runner_state_path(data_dir: &Path, feature_id: &str) -> PathBuf {
    runner_state_dir(data_dir, feature_id).join("runner.json")
}

fn write_runner_hash(data_dir: &Path, feature_id: &str, hash: &str) -> Result<(), String> {
    let dir = runner_state_dir(data_dir, feature_id);
    fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear {}: {e}", dir.display()))?;
    let path = runner_state_path(data_dir, feature_id);
    let raw = serde_json::to_string_pretty(&RunnerState {
        context_hash: hash.to_string(),
    })
    .map_err(|e| format!("No se pudo serializar {}: {e}", path.display()))?;
    fs::write(&path, raw).map_err(|e| format!("No se pudo escribir {}: {e}", path.display()))
}

fn read_runner_hash(data_dir: &Path, feature_id: &str) -> Option<String> {
    let raw = fs::read_to_string(runner_state_path(data_dir, feature_id)).ok()?;
    serde_json::from_str::<RunnerState>(&raw)
        .ok()
        .map(|state| state.context_hash)
}

/// Worktree donde corre un paso: el target si lo tiene; la raíz para los pasos
/// de feature. El scope no cambia el `cwd`, va en el encargo.
pub(crate) fn step_directory(feature: &Feature, step: &FeatureStep) -> Result<PathBuf, String> {
    if let Some(target_id) = step.target_id.as_deref() {
        let target = feature
            .targets
            .iter()
            .find(|target| target.id == target_id)
            .ok_or_else(|| format!("El target '{target_id}' no existe en la feature"))?;
        return crate::core::features::safe_join(Path::new(&feature.directory), &target.relative_path);
    }
    Ok(coordinator_directory(feature))
}

/// Worktree de la raíz o de un target, sin depender de un step concreto.
fn worktree_directory(feature: &Feature, target_id: Option<&str>) -> Result<PathBuf, String> {
    match target_id {
        Some(target_id) => {
            let target = feature
                .targets
                .iter()
                .find(|target| target.id == target_id)
                .ok_or_else(|| format!("El target '{target_id}' no existe en la feature"))?;
            crate::core::features::safe_join(Path::new(&feature.directory), &target.relative_path)
        }
        None => Ok(coordinator_directory(feature)),
    }
}

fn coordinator_id(
    state: &AppState,
    feature: &Feature,
    requested: Option<&str>,
) -> Result<Option<String>, String> {
    let profiles = state.profiles.lock().map_err(|_| "estado bloqueado")?;
    let exists = |id: &str| profiles.iter().any(|profile| profile.id == id);
    if let Some(id) = requested.filter(|id| exists(id)) {
        return Ok(Some(id.to_string()));
    }
    let coordinate = feature
        .steps
        .iter()
        .find(|step| step.step_type == "coordinate");
    if let Some(id) = coordinate.and_then(|step| step.profile_id.as_deref())
        && exists(id)
    {
        return Ok(Some(id.to_string()));
    }
    if let Some(named) = profiles.iter().find(|profile| {
        let label = format!("{} {}", profile.id, profile.name).to_lowercase();
        label.contains("coordinador") || label.contains("coordinator")
    }) {
        return Ok(Some(named.id.clone()));
    }
    let default = state
        .settings
        .lock()
        .ok()
        .and_then(|settings| settings.default_profile_id.clone());
    if let Some(id) = default.filter(|id| exists(id)) {
        return Ok(Some(id));
    }
    Ok(profiles.first().map(|profile| profile.id.clone()))
}

fn step_profile_id(
    state: &AppState,
    feature: &Feature,
    step: &FeatureStep,
    requested: Option<&str>,
) -> Result<Option<String>, String> {
    let exists = |id: &str| {
        state
            .profiles
            .lock()
            .map(|profiles| profiles.iter().any(|profile| profile.id == id))
            .unwrap_or(false)
    };
    if let Some(id) = requested.filter(|id| exists(id)) {
        return Ok(Some(id.to_string()));
    }
    if let Some(id) = step.profile_id.as_deref().filter(|id| exists(id)) {
        return Ok(Some(id.to_string()));
    }
    coordinator_id(state, feature, None)
}

/// Perfiles de los pasos que comparten un worktree. La base se siembra con la
/// unión de sus MCPs, skills y plugins.
fn worktree_profile_ids(
    state: &AppState,
    feature: &Feature,
    target_id: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    for step in &feature.steps {
        if step.target_id.as_deref() != target_id {
            continue;
        }
        if let Some(id) = step_profile_id(state, feature, step, None)?
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    Ok(ids)
}

fn manifest_of(state: &AppState, id: &str) -> Result<Option<ProfileManifest>, String> {
    Ok(state
        .profiles
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|profile| profile.id == id)
        .cloned())
}

fn repo_profile_id(state: &AppState, repo_id: Option<&str>) -> Option<String> {
    let repo_id = repo_id?;
    state
        .repos
        .lock()
        .ok()?
        .iter()
        .find(|repo| repo.id == repo_id)
        .and_then(|repo| repo.profile_id.clone())
}

fn subprofile_of(state: &AppState, id: Option<&str>) -> Option<Subprofile> {
    let id = id?;
    state
        .subprofiles
        .lock()
        .ok()?
        .iter()
        .find(|subprofile| subprofile.id == id)
        .cloned()
}

fn worktree_profile_status(
    state: &AppState,
    feature: &Feature,
    target_id: Option<&str>,
    name: String,
) -> Result<FeatureProfileStatus, String> {
    let target = target_id.and_then(|id| feature.targets.iter().find(|target| target.id == id));
    let repo_id = target
        .and_then(|target| target.repo_id.as_deref())
        .or_else(|| {
            feature
                .root
                .as_ref()
                .and_then(|root| root.repo_id.as_deref())
        });
    let repo_profile_id = repo_profile_id(state, repo_id);
    let current_revision = repo_profile_id
        .as_deref()
        .and_then(|id| manifest_of(state, id).ok().flatten())
        .map(|manifest| manifest.version);
    let subprofile_id = target.and_then(|target| target.subprofile_id.clone());
    let subprofile_current = subprofile_of(state, subprofile_id.as_deref())
        .map(|subprofile| subprofile.version)
        .or_else(|| subprofile_id.as_ref().map(|_| 1));
    let lock = profiles::read_lock(&target_state_dir(&state.data_dir, &feature.id, target_id));
    let frozen_revision = lock
        .as_ref()
        .and_then(|lock| lock.repo_profile_revision.or(lock.profile_version));
    let subprofile_frozen = lock.as_ref().and_then(|lock| lock.subprofile_version);
    let profile_changed = match (repo_profile_id.as_deref(), lock.as_ref()) {
        (Some(current), Some(lock)) => lock.profile_id.as_deref() != Some(current),
        _ => false,
    };
    let pending = profile_changed
        || match (current_revision, frozen_revision) {
            (Some(current), Some(frozen)) => current > frozen,
            (Some(_), None) => true,
            _ => false,
        }
        || match (subprofile_current, subprofile_frozen) {
            (Some(current), Some(frozen)) => current > frozen,
            (Some(_), None) => subprofile_id.is_some(),
            _ => false,
        };
    Ok(FeatureProfileStatus {
        target_id: target_id.map(|id| id.to_string()),
        name,
        profile_id: repo_profile_id,
        current_revision,
        frozen_revision,
        subprofile_id,
        subprofile_current,
        subprofile_frozen,
        pending,
    })
}

pub fn feature_profile_status(
    state: &AppState,
    feature_id: String,
) -> Result<Vec<FeatureProfileStatus>, String> {
    let feature = feature_of(&state, &feature_id)?;
    let mut statuses = vec![worktree_profile_status(
        &state,
        &feature,
        None,
        feature
            .root
            .as_ref()
            .map(|root| root.name.clone())
            .unwrap_or_else(|| feature.name.clone()),
    )?];
    for target in &feature.targets {
        statuses.push(worktree_profile_status(
            &state,
            &feature,
            Some(&target.id),
            target.name.clone(),
        )?);
    }
    Ok(statuses)
}

/// Actualiza la base congelada de la raíz o de un target a la revisión actual
/// del perfil del repo y de su subperfil. Conserva las instrucciones de la
/// feature y los agentes que hayan sumado los roles. Si había servidor, lo para:
/// el siguiente paso lo arranca con el contexto nuevo.
pub async fn update_feature_target_profile(
    state: &AppState,
    feature_id: String,
    target_id: Option<String>,
) -> Result<FeatureProfileStatus, String> {
    let feature = feature_of(&state, &feature_id)?;
    let state_dir = target_state_dir(&state.data_dir, &feature.id, target_id.as_deref());
    let target = target_id
        .as_deref()
        .and_then(|id| feature.targets.iter().find(|target| target.id == id));
    let repo_id = target
        .and_then(|target| target.repo_id.as_deref())
        .or_else(|| {
            feature
                .root
                .as_ref()
                .and_then(|root| root.repo_id.as_deref())
        });
    let repo_profile_id = repo_profile_id(&state, repo_id)
        .ok_or_else(|| "El repo del worktree no tiene perfil asignado.".to_string())?;
    let repo_manifest = manifest_of(&state, &repo_profile_id)?
        .ok_or_else(|| "El perfil del repo ya no existe".to_string())?;
    let subprofile = subprofile_of(
        &state,
        target.and_then(|target| target.subprofile_id.as_deref()),
    );
    let profiles_root = state.profiles_root();
    let feature_for_lock = feature.clone();
    let target_id_for_lock = target_id.clone();
    let state_dir_for_lock = state_dir.clone();
    let (warnings, worktree_root) = blocking("actualizar la base del target", move || {
        fs::create_dir_all(&state_dir_for_lock)
            .map_err(|e| format!("No se pudo crear {}: {e}", state_dir_for_lock.display()))?;
        let previous = profiles::read_lock(&state_dir_for_lock);
        let (mut lock, mut warnings) = profiles::freeze(&repo_manifest, &profiles_root)?;
        profiles::apply_subprofile(&mut lock, subprofile.as_ref());
        if let Some(previous) = previous {
            lock.agents_md = previous.agents_md;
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
        if !feature_for_lock.instructions.trim().is_empty()
            && lock
                .agents_md
                .as_deref()
                .is_none_or(|text| text.trim().is_empty())
        {
            lock.agents_md = Some(feature_for_lock.instructions.clone());
        }
        apply_feature_agents_layers(&mut lock, &feature_for_lock, target_id_for_lock.as_deref());
        profiles::write_lock(&state_dir_for_lock, &lock)?;
        warnings.push("Base actualizada; el worktree usará el contexto nuevo al arrancar.".into());

        // Solo se para el servidor de este worktree; la raíz y los demás targets
        // conservan el suyo. El siguiente arranque materializa el contexto nuevo.
        let worktree = worktree_directory(&feature_for_lock, target_id_for_lock.as_deref())?;
        let worktree_root = fs::canonicalize(&worktree)
            .unwrap_or(worktree)
            .to_string_lossy()
            .to_string();
        Ok((warnings, worktree_root))
    })
    .await?;
    let mut to_stop = Vec::new();
    {
        let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
        let keys: Vec<String> = servers
            .iter()
            .filter(|(hash, handle)| {
                handle.features.iter().any(|id| id == &feature.id)
                    && context::read_meta(&context::context_dir(&state.data_dir, hash))
                        .map(|meta| meta.root == worktree_root)
                        .unwrap_or(false)
            })
            .map(|(hash, _)| hash.clone())
            .collect();
        for key in keys {
            let mut empty = false;
            if let Some(handle) = servers.get_mut(&key) {
                handle.features.retain(|id| id != &feature.id);
                empty = handle.is_empty();
            }
            if empty && let Some(handle) = servers.remove(&key) {
                to_stop.push(handle);
            }
        }
    }
    let stopped = !to_stop.is_empty();
    for handle in to_stop {
        server::stop(handle).await;
    }
    // Si el worktree estaba arrancado, se vuelve a levantar con el contexto
    // nuevo. Para un target se usa el primer paso que viva en él; para la raíz,
    // el coordinador.
    if stopped {
        if let Some(step) = feature
            .steps
            .iter()
            .find(|step| step.target_id.as_deref() == target_id.as_deref())
        {
            let _ =
                start_feature_step_runner(state, feature.id.clone(), step.id.clone(), None)
                    .await;
        } else if target_id.is_none() {
            let _ = start_feature_runner(state, feature.id.clone(), None).await;
        }
    }
    let mut status = worktree_profile_status(
        &state,
        &feature,
        target_id.as_deref(),
        target
            .map(|target| target.name.clone())
            .unwrap_or_else(|| feature.name.clone()),
    )?;
    status.pending = false;
    if !warnings.is_empty() {
        eprintln!("[opentemplates] {}", warnings.join(" · "));
    }
    Ok(status)
}

fn feature_workspace(
    feature: &Feature,
    directory: &Path,
    repo_id: Option<String>,
    profile_id: Option<&str>,
    name: String,
    branch: Option<String>,
) -> Workspace {
    Workspace {
        id: feature.id.clone(),
        name,
        repo_id,
        project_path: directory.to_string_lossy().to_string(),
        mode: WorkspaceMode::Worktree,
        branch,
        worktree_path: Some(directory.to_string_lossy().to_string()),
        profile_id: profile_id.map(|id| id.to_string()),
        issue: feature.issue.clone(),
        created_at: now_ms(),
        updated_at: now_ms(),
        ..Workspace::default()
    }
}

fn non_empty(text: &str) -> Option<String> {
    Some(text.trim().to_string()).filter(|text| !text.is_empty())
}

/// Pinta en el lock las capas AGENTS.md propias de la feature. Cada capa se
/// suma después de la del perfil o subperfil correspondiente; no toca el perfil
/// ni los AGENTS.md reales del checkout, así que el resto del equipo no cambia.
fn apply_feature_agents_layers(lock: &mut ProfileLock, feature: &Feature, target_id: Option<&str>) {
    lock.feature_global_agents_md = non_empty(&feature.global_instructions);
    match target_id {
        None => {
            lock.feature_repo_agents_md = feature
                .root
                .as_ref()
                .and_then(|root| non_empty(&root.instructions));
            lock.feature_subprofile_agents_md = None;
        }
        Some(id) => {
            let target = feature.targets.iter().find(|target| target.id == id);
            let instructions = target.and_then(|target| non_empty(&target.instructions));
            let has_subprofile = target.is_some_and(|target| target.subprofile_id.is_some());
            if has_subprofile {
                lock.feature_repo_agents_md = None;
                lock.feature_subprofile_agents_md = instructions;
            } else {
                lock.feature_repo_agents_md = instructions;
                lock.feature_subprofile_agents_md = None;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn start_runner(
    state: &AppState,
    feature: &Feature,
    mut workspace: Workspace,
    workspace_dir: &Path,
    session_directory: &Path,
    state_dir: &Path,
    chosen: Option<String>,
    previous_hash: Option<&str>,
    seed_profiles: &[String],
    subprofile: Option<Subprofile>,
    target_id: Option<&str>,
) -> Result<FeatureRunnerInfo, String> {
    let profile_id =
        chosen.ok_or_else(|| "Crea un perfil antes de lanzar la sesión.".to_string())?;
    let manifest = manifest_of(state, &profile_id)?
        .ok_or_else(|| format!("El perfil '{profile_id}' no existe"))?;
    let repo_profile_id = repo_profile_id(state, workspace.repo_id.as_deref());
    let repo_manifest = match repo_profile_id.as_deref() {
        Some(id) => manifest_of(state, id)?,
        None => None,
    };
    let mut seed_manifests = Vec::new();
    if repo_manifest.is_none() {
        for id in seed_profiles {
            if id == &profile_id {
                continue;
            }
            if let Some(seed_manifest) = manifest_of(state, id)? {
                seed_manifests.push(seed_manifest);
            }
        }
    }
    let profiles_root = state.profiles_root();
    let data_dir = state.data_dir.clone();
    let state_dir = state_dir.to_path_buf();
    let workspace_dir = workspace_dir.to_path_buf();
    let feature_for_block = feature.clone();
    let subprofile_for_block = subprofile.clone();
    let target_id_for_block = target_id.map(str::to_string);
    let previous_hash = previous_hash.map(str::to_string);

    // La base es del worktree. Si el repo tiene perfil, manda su catálogo y su
    // AGENTS.md; el subperfil añade solo instrucciones. Sin perfil de repo se
    // mantiene la siembra antigua con la unión de los perfiles de los pasos.
    let (workspace, warnings, hash, context_dir) =
        blocking("materializar el runner de la feature", move || {
            let (mut role_lock, mut warnings) = profiles::freeze(&manifest, &profiles_root)?;
            if !feature_for_block.instructions.trim().is_empty() {
                role_lock.agents_md = Some(feature_for_block.instructions.clone());
            }
            let mut base: ProfileLock = match profiles::read_lock(&state_dir) {
                Some(base) => base,
                None => {
                    let mut base = match &repo_manifest {
                        Some(repo_manifest) => {
                            let (base, mut repo_warnings) =
                                profiles::freeze(repo_manifest, &profiles_root)?;
                            warnings.append(&mut repo_warnings);
                            base
                        }
                        None => role_lock.clone(),
                    };
                    if repo_manifest.is_some() {
                        profiles::apply_subprofile(&mut base, subprofile_for_block.as_ref());
                    }
                    if !feature_for_block.instructions.trim().is_empty() {
                        base.agents_md = Some(feature_for_block.instructions.clone());
                    }
                    if repo_manifest.is_none() {
                        for seed_manifest in &seed_manifests {
                            let (seed_lock, mut seed_warnings) =
                                profiles::freeze(seed_manifest, &profiles_root)?;
                            warnings.append(&mut seed_warnings);
                            profiles::merge_base_into(&mut base, &seed_lock);
                        }
                    }
                    base
                }
            };
            profiles::merge_role_into_base(&mut base, &role_lock);
            apply_feature_agents_layers(
                &mut base,
                &feature_for_block,
                target_id_for_block.as_deref(),
            );
            profiles::write_lock(&state_dir, &base)?;

            workspace.profile_id = base.profile_id.clone().or(Some(profile_id));
            workspace.mcp_names = base.mcps.keys().cloned().collect();
            workspace.skills = base.skills.clone();
            workspace.agents = base.agents.clone();
            workspace.commands = base.commands.clone();
            workspace.plugins = base.plugins.clone();
            workspace.model = role_lock.model.clone();
            workspace.models = role_lock.models.clone();

            let (global, global_error) = config::read_global_config();
            let global_dir = config::global_config_dir();
            let root = fingerprint_root(&feature_for_block, &workspace_dir);
            let plan = config::plan_with_lock(&workspace, Some(base), &global_dir, &global);
            let hash = context::fingerprint_without_model(&root, &plan.config, &plan.agents_md);
            let context_dir = context::ensure(&data_dir, &hash, &root)?;
            context::migrate_db(
                &data_dir,
                previous_hash.as_deref(),
                &context_dir,
                &mut warnings,
            );
            let materialized = config::write_plan(&workspace, &state_dir, &context_dir, &plan)?;
            warnings.extend(materialized.warnings);
            if let Some(error) = global_error {
                warnings.push(error);
            }
            context::attach(&data_dir, &hash, &root, &feature_for_block.id)?;
            Ok((workspace, warnings, hash, context_dir))
        })
        .await?;

    let mut info = runner::ensure_server(
        state,
        &workspace,
        &hash,
        &context_dir,
        Owner::Feature(feature.id.clone()),
    )
    .await?;
    info.model = workspace.model.clone();
    info.models = workspace.models.clone();
    for warning in &warnings {
        eprintln!("[opentemplates] {}", warning);
    }

    Ok(FeatureRunnerInfo {
        feature_id: feature.id.clone(),
        profile_id: workspace.profile_id,
        directory: session_directory.to_string_lossy().to_string(),
        context_hash: hash,
        server: info,
        warnings,
    })
}

pub async fn start_feature_runner(
    state: &AppState,
    feature_id: String,
    profile_id: Option<String>,
) -> Result<FeatureRunnerInfo, String> {
    let feature = feature_of(&state, &feature_id)?;
    if feature.flow != "standard" {
        return Err("El flujo rápido no tiene coordinador.".into());
    }
    let directory = coordinator_directory(&feature);
    if !directory.is_dir() {
        return Err(format!(
            "Prepara los worktrees de la feature antes de abrir el coordinador ({}).",
            directory.display()
        ));
    }
    let state_dir = runner_state_dir(&state.data_dir, &feature.id);
    fs::create_dir_all(&state_dir)
        .map_err(|e| format!("No se pudo crear {}: {e}", state_dir.display()))?;

    let chosen = coordinator_id(&state, &feature, profile_id.as_deref())?;
    let repo_id = feature.root.as_ref().and_then(|root| root.repo_id.clone());
    let workspace = feature_workspace(
        &feature,
        &directory,
        repo_id,
        chosen.as_deref(),
        format!("{} · coordinador", feature.name),
        feature.root.as_ref().map(|root| root.branch.clone()),
    );
    let previous_hash = read_runner_hash(&state.data_dir, &feature.id);
    let mut seed_profiles = worktree_profile_ids(&state, &feature, None)?;
    if let Some(id) = &chosen
        && !seed_profiles.contains(id)
    {
        seed_profiles.push(id.clone());
    }
    let info = start_runner(
        &state,
        &feature,
        workspace,
        &directory,
        &directory,
        &state_dir,
        chosen,
        previous_hash.as_deref(),
        &seed_profiles,
        None,
        None,
    )
    .await?;
    write_runner_hash(&state.data_dir, &feature.id, &info.context_hash)?;
    Ok(info)
}

/// Arranca el runner de un paso concreto en el worktree que le toca. Todos los
/// pasos del mismo target comparten base y servidor; un target nuevo abre uno
/// por worktree, nunca uno por rol.
pub async fn start_feature_step_runner(
    state: &AppState,
    feature_id: String,
    step_id: String,
    profile_id: Option<String>,
) -> Result<FeatureRunnerInfo, String> {
    let feature = feature_of(&state, &feature_id)?;
    let step = feature
        .steps
        .iter()
        .find(|step| step.id == step_id)
        .cloned()
        .ok_or_else(|| format!("El paso '{step_id}' no existe en la feature"))?;
    let directory = step_directory(&feature, &step)?;
    if !directory.is_dir() {
        return Err(format!(
            "Prepara los worktrees de la feature antes de lanzar el paso ({}).",
            directory.display()
        ));
    }
    let state_dir = target_state_dir(&state.data_dir, &feature.id, step.target_id.as_deref());
    fs::create_dir_all(&state_dir)
        .map_err(|e| format!("No se pudo crear {}: {e}", state_dir.display()))?;

    let chosen = step_profile_id(&state, &feature, &step, profile_id.as_deref())?;
    let target = step.target_id.as_ref().and_then(|target_id| {
        feature
            .targets
            .iter()
            .find(|target| &target.id == target_id)
    });
    let branch = target
        .map(|target| target.branch.clone())
        .or_else(|| feature.root.as_ref().map(|root| root.branch.clone()));
    let repo_id = target
        .and_then(|target| target.repo_id.clone())
        .or_else(|| feature.root.as_ref().and_then(|root| root.repo_id.clone()));
    let subprofile =
        target.and_then(|target| subprofile_of(&state, target.subprofile_id.as_deref()));
    let workspace = feature_workspace(
        &feature,
        &directory,
        repo_id,
        chosen.as_deref(),
        format!("{} · {}", feature.name, step.step_type),
        branch,
    );
    let target_id = step.target_id.as_deref();
    let mut seed_profiles = worktree_profile_ids(&state, &feature, target_id)?;
    if let Some(id) = &chosen
        && !seed_profiles.contains(id)
    {
        seed_profiles.push(id.clone());
    }
    start_runner(
        &state,
        &feature,
        workspace,
        &directory,
        &directory,
        &state_dir,
        chosen,
        step.context_hash.as_deref(),
        &seed_profiles,
        subprofile,
        target_id,
    )
    .await
}

pub fn feature_runner_status(
    state: &AppState,
    feature_id: String,
) -> Result<Option<FeatureRunnerInfo>, String> {
    let feature = feature_of(&state, &feature_id)?;
    let hash = read_runner_hash(&state.data_dir, &feature.id);
    if feature.flow != "standard" && hash.is_none() {
        return Ok(None);
    }
    let Some(mut server) =
        runner::status_for_owner_hash(&state, &Owner::Feature(feature.id.clone()), hash.as_deref())
    else {
        return Ok(None);
    };
    let coordinate = feature
        .steps
        .iter()
        .find(|step| step.step_type == "coordinate");
    // La sesión puede compartir servidor con otros dueños; el modelo del
    // coordinador se lee de su lock congelado, no del handle compartido.
    if let Some(lock) = profiles::read_lock(&runner_state_dir(&state.data_dir, &feature.id)) {
        server.model = lock.model.clone();
        server.models = lock.models.clone();
    }
    let directory = coordinator_directory(&feature)
        .to_string_lossy()
        .to_string();
    Ok(Some(FeatureRunnerInfo {
        feature_id: feature.id,
        profile_id: coordinate.and_then(|step| step.profile_id.clone()),
        directory,
        context_hash: server.context_hash.clone(),
        server,
        warnings: Vec::new(),
    }))
}

pub async fn stop_feature_runner(
    state: &AppState,
    feature_id: String,
) -> Result<(), String> {
    runner::stop_owner(state, Owner::Feature(feature_id)).await
}

/// Instrucciones comunes de la feature: se pintan en el AGENTS.md de todos sus
/// worktrees.
pub fn feature_instructions(
    state: &AppState,
    feature_id: String,
) -> Result<String, String> {
    Ok(feature_of(&state, &feature_id)?.instructions)
}

pub fn save_feature_instructions(
    state: &AppState,
    feature_id: String,
    content: String,
) -> Result<Feature, String> {
    let mut feature = feature_of(&state, &feature_id)?;
    feature.instructions = content.trim().to_string();
    feature.updated_at = now_ms();
    let instructions =
        (!feature.instructions.trim().is_empty()).then(|| feature.instructions.clone());

    // Las bases ya creadas recogen la capa nueva; el próximo arranque recalcula
    // la huella y migra la DB.
    let mut worktrees: Vec<Option<String>> = vec![None];
    worktrees.extend(feature.targets.iter().map(|target| Some(target.id.clone())));
    for target_id in worktrees {
        let dir = target_state_dir(&state.data_dir, &feature.id, target_id.as_deref());
        if let Some(mut lock) = profiles::read_lock(&dir) {
            lock.agents_md = instructions.clone();
            profiles::write_lock(&dir, &lock)?;
        }
    }

    {
        let mut features = state.features.lock().map_err(|_| "estado bloqueado")?;
        if let Some(existing) = features.iter_mut().find(|item| item.id == feature.id) {
            *existing = feature.clone();
        }
    }
    state.save_features()?;
    Ok(feature)
}

/// Guarda una capa AGENTS.md propia de la feature. `scope` es `global`, `root`
/// (repo principal) o `target` (subrepo, con `target_id`). La capa se suma a la
/// del perfil/subreperfil; no se escribe ningún AGENTS.md del checkout.
pub fn save_feature_agents_layer(
    state: &AppState,
    feature_id: String,
    scope: String,
    target_id: Option<String>,
    content: String,
) -> Result<Feature, String> {
    let mut feature = feature_of(&state, &feature_id)?;
    let text = content.trim().to_string();
    match scope.as_str() {
        "global" => feature.global_instructions = text,
        "root" => {
            let root = feature
                .root
                .as_mut()
                .ok_or_else(|| "La feature no tiene repo principal.".to_string())?;
            root.instructions = text;
        }
        "target" => {
            let id =
                target_id.ok_or_else(|| "Falta el target de la capa AGENTS.md.".to_string())?;
            let target = feature
                .targets
                .iter_mut()
                .find(|target| target.id == id)
                .ok_or_else(|| format!("El target '{id}' no existe en la feature."))?;
            target.instructions = text;
        }
        other => return Err(format!("Capa AGENTS.md desconocida: '{other}'.")),
    }
    feature.updated_at = now_ms();

    // Las bases ya creadas recogen la capa nueva; el próximo arranque recalcula
    // la huella y migra la DB.
    let mut worktrees: Vec<Option<String>> = vec![None];
    worktrees.extend(feature.targets.iter().map(|target| Some(target.id.clone())));
    for key in worktrees {
        let dir = target_state_dir(&state.data_dir, &feature.id, key.as_deref());
        if let Some(mut lock) = profiles::read_lock(&dir) {
            apply_feature_agents_layers(&mut lock, &feature, key.as_deref());
            profiles::write_lock(&dir, &lock)?;
        }
    }

    {
        let mut features = state.features.lock().map_err(|_| "estado bloqueado")?;
        if let Some(existing) = features.iter_mut().find(|item| item.id == feature.id) {
            *existing = feature.clone();
        }
    }
    state.save_features()?;
    Ok(feature)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{FeatureRoot, FeatureScope, FeatureTarget};

    fn feature_and_steps() -> (Feature, FeatureStep, FeatureStep) {
        let feature = Feature {
            id: "feat-1".into(),
            name: "Demo".into(),
            kind: "feature".into(),
            flow: "standard".into(),
            status: "running".into(),
            brief: "demo".into(),
            instructions: String::new(),
            global_instructions: String::new(),
            issue: None,
            directory: "/data/features/feat-1".into(),
            root: Some(FeatureRoot {
                repo_id: None,
                name: "Meta".into(),
                repo_path: "/repos/meta".into(),
                base_branch: "main".into(),
                branch: "feature/demo".into(),
                relative_path: "meta".into(),
                bootstrap: Vec::new(),
                instructions: String::new(),
            }),
            targets: vec![FeatureTarget {
                id: "target-web".into(),
                repo_id: None,
                subprofile_id: None,
                name: "Web".into(),
                repo_path: "/repos/web".into(),
                base_branch: "main".into(),
                branch: "feature/demo".into(),
                relative_path: "meta/repos/web".into(),
                scopes: vec![FeatureScope {
                    id: "scope-front".into(),
                    path: "front".into(),
                }],
                bootstrap: Vec::new(),
                instructions: String::new(),
            }],
            steps: Vec::new(),
            created_at: 1,
            updated_at: 1,
        };
        let coordinate = FeatureStep {
            id: "feat-1:coordinate".into(),
            step_type: "coordinate".into(),
            target_id: None,
            scope_id: None,
            profile_id: Some("coord".into()),
            agent_id: None,
            depends_on: Vec::new(),
            status: "done".into(),
            session_id: None,
            context_hash: None,
        };
        let implement = FeatureStep {
            id: "feat-1:implement:target-web:scope-front".into(),
            step_type: "implement".into(),
            target_id: Some("target-web".into()),
            scope_id: Some("scope-front".into()),
            profile_id: None,
            agent_id: None,
            depends_on: Vec::new(),
            status: "pending".into(),
            session_id: None,
            context_hash: None,
        };
        (feature, coordinate, implement)
    }

    #[test]
    fn el_paso_de_target_usa_su_worktree_y_el_de_feature_la_raiz() {
        let (feature, coordinate, implement) = feature_and_steps();
        assert_eq!(
            step_directory(&feature, &coordinate).unwrap(),
            PathBuf::from("/data/features/feat-1/meta")
        );
        assert_eq!(
            step_directory(&feature, &implement).unwrap(),
            PathBuf::from("/data/features/feat-1/meta/repos/web")
        );
    }

    #[test]
    fn el_lock_de_un_target_no_es_el_del_coordinador() {
        let data = Path::new("/data");
        let coordinator = runner_state_dir(data, "feat-1").join("profile.lock.json");
        let target = target_state_dir(data, "feat-1", Some("feat-1:implement:web:scope-front"))
            .join("profile.lock.json");
        assert_ne!(target, coordinator);
        assert!(target.starts_with("/data/features/feat-1/.runner/targets"));
        assert_eq!(
            target_state_dir(data, "feat-1", None),
            runner_state_dir(data, "feat-1")
        );
    }

    #[test]
    fn el_id_del_paso_se_sanea_para_la_ruta() {
        assert_eq!(
            sanitize_step_id("feat-1:implement:target-web:scope-front"),
            "feat-1-implement-target-web-scope-front"
        );
        assert_eq!(sanitize_step_id("::::"), "step");
        assert!(!sanitize_step_id(&"x".repeat(200)).contains('/'));
        assert!(sanitize_step_id(&"x".repeat(200)).len() <= 96);
    }

    #[test]
    fn las_capas_de_la_feature_se_suman_sin_pisar_las_del_perfil() {
        let (mut feature, _, _) = feature_and_steps();
        feature.global_instructions = "global feature".into();
        if let Some(root) = feature.root.as_mut() {
            root.instructions = "repo raíz".into();
        }
        feature.targets[0].instructions = "subrepo".into();

        let mut root_lock = ProfileLock {
            global_agents_md: Some("global perfil".into()),
            repo_agents_md: Some("repo perfil".into()),
            ..ProfileLock::default()
        };
        apply_feature_agents_layers(&mut root_lock, &feature, None);
        assert_eq!(root_lock.global_agents_md.as_deref(), Some("global perfil"));
        assert_eq!(
            root_lock.feature_global_agents_md.as_deref(),
            Some("global feature")
        );
        assert_eq!(
            root_lock.feature_repo_agents_md.as_deref(),
            Some("repo raíz")
        );
        assert_eq!(root_lock.feature_subprofile_agents_md, None);

        let mut target_lock = ProfileLock {
            subprofile_agents_md: Some("subperfil".into()),
            ..ProfileLock::default()
        };
        apply_feature_agents_layers(&mut target_lock, &feature, Some(&feature.targets[0].id));
        assert_eq!(
            target_lock.feature_repo_agents_md.as_deref(),
            Some("subrepo")
        );

        // Con subperfil, la capa de la feature va después de la del subperfil.
        feature.targets[0].subprofile_id = Some("sub-1".into());
        apply_feature_agents_layers(&mut target_lock, &feature, Some(&feature.targets[0].id));
        assert_eq!(target_lock.feature_repo_agents_md, None);
        assert_eq!(
            target_lock.feature_subprofile_agents_md.as_deref(),
            Some("subrepo")
        );
    }
}
