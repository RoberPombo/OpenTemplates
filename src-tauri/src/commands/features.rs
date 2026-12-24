//! Comandos de features: alta, artefactos, provisión y borrado.

use super::common::{blocking, now_ms};
use crate::model::{
    Feature, FeatureArtifact, FeatureDeleteOutcome, FeatureDeletePreview, FeatureProvisionOutcome,
    Subprofile,
};
use crate::runner::{self, Owner};
use crate::state::AppState;
use tauri::State;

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
pub(crate) fn ensure_target_subprofiles(
    state: &AppState,
    feature: &mut Feature,
) -> Result<(), String> {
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

pub(crate) fn save_feature_inner(state: &AppState, feature: Feature) -> Result<Feature, String> {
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

pub(crate) fn write_feature_artifact_inner(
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
    let data_dir = state.data_dir.clone();
    let feature_for_delete = feature.clone();
    let outcome = blocking("borrar la feature", move || {
        crate::feature_delete::delete(&feature_for_delete, force_dirty, &data_dir)
    })
    .await?;
    if !outcome.feature_deleted {
        return Ok(outcome);
    }
    remove_feature_record(&state, &feature.id)?;
    Ok(outcome)
}

#[cfg(test)]
pub(crate) fn delete_feature_inner(
    state: &AppState,
    feature: Feature,
    force_dirty: bool,
) -> Result<FeatureDeleteOutcome, String> {
    let outcome = crate::feature_delete::delete(&feature, force_dirty, &state.data_dir)?;
    if !outcome.feature_deleted {
        return Ok(outcome);
    }
    remove_feature_record(state, &feature.id)?;
    Ok(outcome)
}

fn remove_feature_record(state: &AppState, feature_id: &str) -> Result<(), String> {
    let previous = {
        let mut features = state.features.lock().map_err(|_| "estado bloqueado")?;
        let previous = features.clone();
        let before = features.len();
        features.retain(|item| item.id != feature_id);
        if features.len() == before {
            return Err(format!("La feature '{feature_id}' no existe"));
        }
        previous
    };
    if let Err(err) = state.save_features() {
        let mut features = state.features.lock().map_err(|_| "estado bloqueado")?;
        *features = previous;
        return Err(format!(
            "La feature se limpió, pero no se pudo guardar features.json: {err}"
        ));
    }
    Ok(())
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
    state.save_features()?;
    Ok(FeatureProvisionOutcome {
        feature,
        worktrees,
        warnings,
        errors,
        applied,
        blocked,
    })
}

pub(crate) fn feature_of(state: &AppState, id: &str) -> Result<Feature, String> {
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
