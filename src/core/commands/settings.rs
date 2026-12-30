//! Comandos de recursos de proceso y ajustes globales.

use crate::core::model::AppSettings;
use crate::core::state::{AppState, expand_tilde};
use std::fs;

// ---------------------------------------------------------------------------
// Recursos
// ---------------------------------------------------------------------------

pub async fn resources(pid: Option<u32>) -> crate::core::resources::ResourceUsage {
    crate::core::resources::snapshot(pid).await
}

// ---------------------------------------------------------------------------
// Ajustes
// ---------------------------------------------------------------------------

pub fn get_settings(state: &AppState) -> AppSettings {
    let mut settings = state
        .settings
        .lock()
        .map(|items| items.clone())
        .unwrap_or_default();
    settings.worktrees_root = Some(state.worktrees_root().to_string_lossy().to_string());
    settings
}

pub fn save_settings(
    state: &AppState,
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
    stored.version = crate::core::store::STORE_VERSION;
    stored.worktrees_root = root.map(|root| root.to_string_lossy().to_string());
    {
        let mut current = state.settings.lock().map_err(|_| "estado bloqueado")?;
        *current = stored.clone();
    }
    state.save_settings()?;
    Ok(stored)
}
