//! Comandos de perfiles y subperfiles: plantillas, persistencia y AGENTS.md.

use super::common::{now_ms, repo_of};
use crate::config;
use crate::model::{ProfileManifest, Subprofile};
use crate::profiles;
use crate::state::AppState;
use std::fs;
use std::path::Path;
use tauri::State;

// ---------------------------------------------------------------------------
// Templates
// ---------------------------------------------------------------------------

pub(crate) fn normalize_profile_id(raw: &str) -> Result<String, String> {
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

pub(crate) fn persist_profile(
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
    state.save_profiles()?;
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
    state.save_profiles()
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

pub(crate) fn persist_subprofile(
    state: &AppState,
    mut subprofile: Subprofile,
) -> Result<Subprofile, String> {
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
    state.save_subprofiles()?;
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
    state.save_subprofiles()
}
