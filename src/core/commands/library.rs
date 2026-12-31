//! Comandos de arranque y biblioteca: bootstrap, assets globales y catálogo de modelos.

use super::common::{find_opencode_bin, info_of, profile_pending_for};
use crate::core::config;
use crate::core::library;
use crate::core::model::{Bootstrap, Library, McpInfo, ModelCost, ModelDetail, ModelLimit, SkillInfo};
use crate::core::runner;
use crate::core::server;
use crate::core::state::AppState;
use std::fs;
use std::path::Path;

pub fn bootstrap(state: &AppState) -> Bootstrap {
    let mut running = Vec::new();
    if let Ok(mut servers) = state.servers.lock() {
        // Solo se descartan procesos activos que murieron; los contextos en
        // arranque o suspendidos conservan sus dueños para poder reanudarse.
        let dead: Vec<String> = servers
            .iter_mut()
            .filter_map(|(id, handle)| {
                (handle.state == server::ContextProcessState::Active && !server::is_alive(handle))
                    .then(|| id.clone())
            })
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

pub fn list_library() -> Library {
    library::scan()
}

pub fn list_mcps() -> Vec<McpInfo> {
    config::list_mcps()
}

pub fn list_skills(project_path: Option<String>) -> Vec<SkillInfo> {
    library::list_skills(project_path.as_deref())
}

pub(crate) fn json_text(value: Option<&serde_json::Value>) -> Option<String> {
    value
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
}

pub(crate) fn json_flag(value: Option<&serde_json::Value>) -> Option<bool> {
    value.and_then(serde_json::Value::as_bool)
}

pub(crate) fn json_count(value: Option<&serde_json::Value>) -> Option<u64> {
    value.and_then(serde_json::Value::as_u64)
}

pub(crate) fn json_amount(value: Option<&serde_json::Value>) -> Option<f64> {
    value.and_then(serde_json::Value::as_f64)
}

pub(crate) fn json_texts(value: Option<&serde_json::Value>) -> Vec<String> {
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

pub(crate) fn model_detail(key: &str, registry: &serde_json::Value) -> ModelDetail {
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
pub async fn list_available_models() -> Result<Vec<ModelDetail>, String> {
    tokio::task::spawn_blocking(|| {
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
