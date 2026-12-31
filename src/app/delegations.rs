//! Delegaciones desde la UI: formulario, validación y lista por workspace.
//!
//! La lógica de dominio (límite de activas, profundidad, modelo, títulos y
//! serialización versionada) se reutiliza de `core::domain::delegation`; aquí
//! solo se adapta el formulario de Slint y se persiste el archivo del workspace.

use std::fs;
use std::path::{Path, PathBuf};

use crate::core::domain::delegation::{
    CreateDelegationInput, Delegation, DelegationModel, DelegationStatus, create_delegation,
    parse_delegations, serialize_delegations,
};
use crate::core::state::AppState;
use crate::core::store::sanitize_id;
use crate::DelegationItem;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DelegationForm {
    pub parent_session: String,
    pub task: String,
    pub context: String,
    pub acceptance: String,
    pub agent: String,
    pub budget: String,
    pub model: String,
}

#[derive(Debug, Clone)]
pub struct DelegationSnapshot {
    pub workspace_id: String,
    pub delegations: Vec<Delegation>,
}

#[derive(Debug, Clone)]
pub struct DelegationSaved {
    pub snapshot: DelegationSnapshot,
    pub delegation: Delegation,
    pub summary: String,
}

fn storage_path(data_dir: &Path, workspace_id: &str) -> PathBuf {
    data_dir
        .join("delegations")
        .join(format!("{}.json", sanitize_id(workspace_id)))
}

fn load_delegations(state: &AppState, workspace_id: &str) -> Result<Vec<Delegation>, String> {
    let path = storage_path(&state.data_dir, workspace_id);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => Some(raw),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(format!(
                "No se pudieron leer las delegaciones de '{}': {error}",
                path.display()
            ));
        }
    };
    Ok(parse_delegations(raw.as_deref()))
}

fn save_delegations(
    state: &AppState,
    workspace_id: &str,
    delegations: &[Delegation],
) -> Result<(), String> {
    let path = storage_path(&state.data_dir, workspace_id);
    let dir = path
        .parent()
        .ok_or_else(|| "Ruta de delegaciones inválida".to_string())?;
    fs::create_dir_all(dir)
        .map_err(|error| format!("No se pudo crear {}: {error}", dir.display()))?;
    let raw = serialize_delegations(delegations);
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, raw)
        .map_err(|error| format!("No se pudo escribir {}: {error}", tmp.display()))?;
    fs::rename(&tmp, &path)
        .map_err(|error| format!("No se pudo guardar {}: {error}", path.display()))
}

fn workspace_exists(state: &AppState, workspace_id: &str) -> Result<(), String> {
    let id = workspace_id.trim();
    if id.is_empty() {
        return Err("Selecciona un workspace.".into());
    }
    let workspaces = state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?;
    if !workspaces.iter().any(|workspace| workspace.id == id) {
        return Err(format!("El workspace '{id}' no existe."));
    }
    Ok(())
}

fn parse_budget(raw: &str) -> Result<Option<f64>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let normalized = trimmed.replace(',', ".");
    normalized
        .parse::<f64>()
        .map(Some)
        .map_err(|_| "El presupuesto debe ser un número mayor que 0.".to_string())
}

fn parse_model(raw: &str) -> Result<Option<DelegationModel>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let (reference, name) = match trimmed.split_once('|') {
        Some((reference, name)) => (reference.trim(), Some(name.trim())),
        None => (trimmed, None),
    };
    let Some((provider_id, model_id)) = reference.split_once('/') else {
        return Err("El modelo destino debe ser provider/modelo (opcional |Nombre).".into());
    };
    let provider_id = provider_id.trim();
    let model_id = model_id.trim();
    if provider_id.is_empty() || model_id.is_empty() {
        return Err("El modelo destino debe ser provider/modelo (opcional |Nombre).".into());
    }
    let name = name
        .filter(|name| !name.is_empty())
        .unwrap_or(model_id)
        .to_string();
    Ok(Some(DelegationModel {
        provider_id: provider_id.to_string(),
        id: model_id.to_string(),
        name,
    }))
}

/// Lista las delegaciones persistidas del workspace.
pub fn refresh(state: &AppState, workspace_id: &str) -> Result<DelegationSnapshot, String> {
    let workspace_id = workspace_id.trim().to_string();
    if workspace_id.is_empty() {
        return Ok(DelegationSnapshot {
            workspace_id,
            delegations: Vec::new(),
        });
    }
    workspace_exists(state, &workspace_id)?;
    let delegations = load_delegations(state, &workspace_id)?;
    Ok(DelegationSnapshot {
        workspace_id,
        delegations,
    })
}

/// Valida el formulario con el dominio, persiste la delegación y devuelve la
/// lista actualizada del workspace.
pub fn create(
    state: &AppState,
    workspace_id: &str,
    form: &DelegationForm,
    now: i64,
) -> Result<DelegationSaved, String> {
    let workspace_id = workspace_id.trim();
    workspace_exists(state, workspace_id)?;
    let existing = load_delegations(state, workspace_id)?;
    let delegation = create_delegation(CreateDelegationInput {
        id: format!("del-{}", uuid::Uuid::new_v4().simple()),
        parent_session_id: form.parent_session.clone(),
        task: form.task.clone(),
        context: Some(form.context.clone()),
        acceptance: form.acceptance.clone(),
        agent_id: Some(form.agent.clone()),
        model: parse_model(&form.model)?,
        parent_depth: 0,
        budget_usd: parse_budget(&form.budget)?,
        existing: Some(existing.clone()),
        now: Some(now),
    })?;
    let mut delegations = existing;
    delegations.push(delegation.clone());
    save_delegations(state, workspace_id, &delegations)?;
    Ok(DelegationSaved {
        snapshot: DelegationSnapshot {
            workspace_id: workspace_id.to_string(),
            delegations,
        },
        summary: format!("Delegación creada: {}", delegation.title),
        delegation,
    })
}

fn status_label(status: DelegationStatus) -> &'static str {
    match status {
        DelegationStatus::Running => "en curso",
        DelegationStatus::Waiting => "esperando",
        DelegationStatus::Succeeded => "terminada",
        DelegationStatus::Failed => "fallida",
        DelegationStatus::Cancelled => "cancelada",
    }
}

pub fn delegation_item(delegation: &Delegation) -> DelegationItem {
    let mut detail = vec![format!("padre {}", delegation.parent_session_id)];
    detail.push(format!("profundidad {}", delegation.depth));
    if let Some(agent) = delegation.agent_id.as_deref().filter(|id| !id.is_empty()) {
        detail.push(format!("agente {agent}"));
    }
    if let Some(model) = &delegation.model {
        detail.push(format!("modelo {}", model.name));
    }
    detail.push(format!("coste {:.3} USD", delegation.cost));
    if let Some(budget) = delegation.budget_usd {
        detail.push(format!("presupuesto {budget:.2} USD"));
    }
    if let Some(error) = delegation.error.as_deref().filter(|text| !text.is_empty()) {
        detail.push(format!("error: {error}"));
    }
    if let Some(summary) = delegation.summary.as_deref().filter(|text| !text.is_empty()) {
        detail.push(format!("resumen: {summary}"));
    }
    DelegationItem {
        id: delegation.id.as_str().into(),
        title: delegation.title.as_str().into(),
        status: status_label(delegation.status).into(),
        detail: detail.join(" · ").into(),
    }
}

pub fn delegation_items(delegations: &[Delegation]) -> Vec<DelegationItem> {
    delegations.iter().map(delegation_item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{Workspace, WorkspaceMode};
    use std::path::PathBuf;

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-delegations-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn state_with_workspace(label: &str) -> (PathBuf, AppState) {
        let root = temp_root(label);
        let state = AppState::load(root.join("data"));
        state.workspaces.lock().unwrap().push(Workspace {
            id: "w1".into(),
            name: "Demo".into(),
            mode: WorkspaceMode::Adhoc,
            ..Workspace::default()
        });
        (root, state)
    }

    fn form() -> DelegationForm {
        DelegationForm {
            parent_session: "ses-parent".into(),
            task: "Añade validación al formulario".into(),
            context: "Solo los campos de alta".into(),
            acceptance: "Tests en verde".into(),
            agent: "build".into(),
            budget: "0.5".into(),
            model: "openai/gpt|GPT".into(),
        }
    }

    #[test]
    fn crea_lista_persiste_y_mapea_delegaciones() {
        let (root, state) = state_with_workspace("crear");
        let saved = create(&state, "w1", &form(), 1000).unwrap();
        assert_eq!(saved.delegation.parent_session_id, "ses-parent");
        assert_eq!(saved.delegation.depth, 1);
        assert_eq!(saved.delegation.status, DelegationStatus::Running);
        assert_eq!(saved.delegation.budget_usd, Some(0.5));
        assert_eq!(saved.delegation.cost, 0.0);
        assert_eq!(
            saved.delegation.model,
            Some(DelegationModel {
                provider_id: "openai".into(),
                id: "gpt".into(),
                name: "GPT".into(),
            })
        );
        assert!(saved.summary.contains("Delegación creada"));
        assert_eq!(saved.snapshot.delegations.len(), 1);

        let items = delegation_items(&saved.snapshot.delegations);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].status.as_str(), "en curso");
        assert!(items[0].title.as_str().contains("Delegación ·"));
        assert!(items[0].detail.as_str().contains("padre ses-parent"));
        assert!(items[0].detail.as_str().contains("agente build"));
        assert!(items[0].detail.as_str().contains("modelo GPT"));

        let listed = refresh(&state, "w1").unwrap();
        assert_eq!(listed.delegations.len(), 1);
        assert_eq!(listed.delegations[0].id, saved.delegation.id);
        let raw = fs::read_to_string(storage_path(&state.data_dir, "w1")).unwrap();
        assert!(raw.contains("\"version\":1"));
        assert!(parse_delegations(Some(&raw)).len() == 1);

        // El filtro de workspace vacío devuelve lista vacía sin tocar disco.
        let empty = refresh(&state, "  ").unwrap();
        assert!(empty.delegations.is_empty());

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn valida_formulario_y_limite_de_activas() {
        let (root, state) = state_with_workspace("validar");
        let invalid = [
            (
                DelegationForm {
                    task: " ".into(),
                    ..form()
                },
                "La tarea es obligatoria.",
            ),
            (
                DelegationForm {
                    acceptance: String::new(),
                    ..form()
                },
                "El criterio de aceptación es obligatorio.",
            ),
            (
                DelegationForm {
                    parent_session: String::new(),
                    ..form()
                },
                "La delegación necesita una sesión padre.",
            ),
            (
                DelegationForm {
                    budget: "0".into(),
                    ..form()
                },
                "El presupuesto debe ser un número mayor que 0.",
            ),
            (
                DelegationForm {
                    budget: "mucho".into(),
                    ..form()
                },
                "El presupuesto debe ser un número mayor que 0.",
            ),
            (
                DelegationForm {
                    model: "sin-slash".into(),
                    ..form()
                },
                "El modelo destino debe ser provider/modelo",
            ),
        ];
        for (candidate, expected) in invalid {
            let error = create(&state, "w1", &candidate, 10).unwrap_err();
            assert!(error.contains(expected), "{error} -> {expected}");
        }
        assert!(refresh(&state, "w1").unwrap().delegations.is_empty());
        assert!(create(&state, "no-existe", &form(), 10).is_err());
        assert!(create(&state, " ", &form(), 10).is_err());

        for index in 0..3 {
            create(&state, "w1", &form(), 10 + index).unwrap();
        }
        let error = create(&state, "w1", &form(), 20).unwrap_err();
        assert!(error.contains("delegaciones activas"), "{error}");
        assert_eq!(refresh(&state, "w1").unwrap().delegations.len(), 3);

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ignora_json_corrupto_y_tolera_entradas_invalidas() {
        let (root, state) = state_with_workspace("corrupto");
        let path = storage_path(&state.data_dir, "w1");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "no es json").unwrap();
        assert!(refresh(&state, "w1").unwrap().delegations.is_empty());
        fs::write(&path, r#"{"version":1,"delegations":[{"id":"x"}]}"#).unwrap();
        assert!(refresh(&state, "w1").unwrap().delegations.is_empty());

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
