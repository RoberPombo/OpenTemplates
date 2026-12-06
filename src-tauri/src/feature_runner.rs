//! Runner de la feature: un contexto y un servidor por worktree. El coordinador
//! y los pasos que viven en la raíz comparten la base de la raíz; cada target
//! tiene la suya. Los perfiles de los pasos solo añaden agentes, modelo y
//! filtros, así que no abren servidores nuevos.
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::config;
use crate::context;
use crate::model::{
    Feature, FeatureRunnerInfo, FeatureStep, ProfileLock, ProfileManifest, Workspace, WorkspaceMode,
};
use crate::profiles;
use crate::runner::{self, Owner};
use crate::state::AppState;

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
        return crate::features::safe_join(Path::new(&feature.directory), &target.relative_path);
    }
    Ok(coordinator_directory(feature))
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

fn feature_workspace(
    feature: &Feature,
    directory: &Path,
    profile_id: Option<&str>,
    name: String,
    branch: Option<String>,
) -> Workspace {
    Workspace {
        id: feature.id.clone(),
        name,
        repo_id: feature.root.as_ref().and_then(|root| root.repo_id.clone()),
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
) -> Result<FeatureRunnerInfo, String> {
    let profile_id =
        chosen.ok_or_else(|| "Crea un perfil antes de lanzar la sesión.".to_string())?;
    let manifest = manifest_of(state, &profile_id)?
        .ok_or_else(|| format!("El perfil '{profile_id}' no existe"))?;
    let (mut role_lock, mut warnings) = profiles::freeze(&manifest, &state.profiles_root())?;
    if !feature.instructions.trim().is_empty() {
        role_lock.agents_md = Some(feature.instructions.clone());
    }

    // La base es del worktree. Al crearla se siembra con la unión de los perfiles
    // que viven en él; después, los roles solo suman agentes, comandos y filtros.
    let mut base: ProfileLock = match profiles::read_lock(state_dir) {
        Some(base) => base,
        None => {
            let mut base = role_lock.clone();
            for id in seed_profiles {
                if id == &profile_id {
                    continue;
                }
                let Some(seed_manifest) = manifest_of(state, id)? else {
                    continue;
                };
                let (seed_lock, mut seed_warnings) =
                    profiles::freeze(&seed_manifest, &state.profiles_root())?;
                warnings.append(&mut seed_warnings);
                profiles::merge_base_into(&mut base, &seed_lock);
            }
            base
        }
    };
    profiles::merge_role_into_base(&mut base, &role_lock);
    profiles::write_lock(state_dir, &base)?;

    workspace.mcp_names = base.mcps.keys().cloned().collect();
    workspace.skills = base.skills.clone();
    workspace.agents = base.agents.clone();
    workspace.commands = base.commands.clone();
    workspace.plugins = base.plugins.clone();
    workspace.model = role_lock.model.clone();
    workspace.models = role_lock.models.clone();

    let (global, global_error) = config::read_global_config();
    let global_dir = config::global_config_dir();
    let root = fingerprint_root(feature, workspace_dir);
    let plan = config::plan_with_lock(&workspace, Some(base), &global_dir, &global);
    let hash = context::fingerprint_without_model(&root, &plan.config, &plan.agents_md);
    let context_dir = context::ensure(&state.data_dir, &hash, &root)?;
    context::migrate_db(&state.data_dir, previous_hash, &context_dir, &mut warnings);
    let materialized = config::write_plan(&workspace, state_dir, &context_dir, &plan)?;
    warnings.extend(materialized.warnings);
    if let Some(error) = global_error {
        warnings.push(error);
    }
    context::attach(&state.data_dir, &hash, &root, &feature.id)?;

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

#[tauri::command]
pub async fn start_feature_runner(
    state: State<'_, AppState>,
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
    let workspace = feature_workspace(
        &feature,
        &directory,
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
    )
    .await?;
    write_runner_hash(&state.data_dir, &feature.id, &info.context_hash)?;
    Ok(info)
}

/// Arranca el runner de un paso concreto en el worktree que le toca. Todos los
/// pasos del mismo target comparten base y servidor; un target nuevo abre uno
/// por worktree, nunca uno por rol.
#[tauri::command]
pub async fn start_feature_step_runner(
    state: State<'_, AppState>,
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
    let branch = step
        .target_id
        .as_ref()
        .and_then(|target_id| {
            feature
                .targets
                .iter()
                .find(|target| &target.id == target_id)
        })
        .map(|target| target.branch.clone())
        .or_else(|| feature.root.as_ref().map(|root| root.branch.clone()));
    let workspace = feature_workspace(
        &feature,
        &directory,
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
    )
    .await
}

#[tauri::command]
pub fn feature_runner_status(
    state: State<'_, AppState>,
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

#[tauri::command]
pub async fn stop_feature_runner(
    state: State<'_, AppState>,
    feature_id: String,
) -> Result<(), String> {
    runner::stop_owner(state, Owner::Feature(feature_id)).await
}

/// Instrucciones comunes de la feature: se pintan en el AGENTS.md de todos sus
/// worktrees.
#[tauri::command]
pub fn feature_instructions(
    state: State<'_, AppState>,
    feature_id: String,
) -> Result<String, String> {
    Ok(feature_of(&state, &feature_id)?.instructions)
}

#[tauri::command]
pub fn save_feature_instructions(
    state: State<'_, AppState>,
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
    state.save()?;
    Ok(feature)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{FeatureRoot, FeatureScope, FeatureTarget};

    fn feature_and_steps() -> (Feature, FeatureStep, FeatureStep) {
        let feature = Feature {
            id: "feat-1".into(),
            name: "Demo".into(),
            kind: "feature".into(),
            flow: "standard".into(),
            status: "running".into(),
            brief: "demo".into(),
            instructions: String::new(),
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
            }),
            targets: vec![FeatureTarget {
                id: "target-web".into(),
                repo_id: None,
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
}
