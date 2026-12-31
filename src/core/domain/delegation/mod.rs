//! Delegación acotada entre sesiones del mismo workspace, portada de
//! `OpenConfApp/src/domain/delegation/delegation.ts`.
//!
//! Dominio puro: sin React, sin SDK y sin relojes globales (las fechas entran
//! como parámetros). La persistencia se serializa como lista versionada.

use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::domain::chat::selection::parse_model_ref;

pub const MAX_DELEGATION_DEPTH: i64 = 2;
/// Límite de delegaciones activas (running/waiting) **por workspace**: la lista
/// persistida es por workspace y cuenta también las hijas de otras sesiones.
pub const MAX_ACTIVE_DELEGATIONS: usize = 3;

/// Clave de metadata de la sesión hija que describe la delegación.
pub const DELEGATION_METADATA_KEY: &str = "opentemplates.delegation";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DelegationStatus {
    Running,
    Waiting,
    Succeeded,
    Failed,
    Cancelled,
}

impl DelegationStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "running" => Some(Self::Running),
            "waiting" => Some(Self::Waiting),
            "succeeded" => Some(Self::Succeeded),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

pub const DELEGATION_STATUSES: [DelegationStatus; 5] = [
    DelegationStatus::Running,
    DelegationStatus::Waiting,
    DelegationStatus::Succeeded,
    DelegationStatus::Failed,
    DelegationStatus::Cancelled,
];

pub fn is_delegation_status(value: &str) -> bool {
    DelegationStatus::parse(value).is_some()
}

pub fn is_delegation_active(delegation: &Delegation) -> bool {
    matches!(
        delegation.status,
        DelegationStatus::Running | DelegationStatus::Waiting
    )
}

pub fn active_delegations_of(delegations: &[Delegation]) -> Vec<Delegation> {
    delegations
        .iter()
        .filter(|delegation| is_delegation_active(delegation))
        .cloned()
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelegationModel {
    #[serde(rename = "providerID")]
    pub provider_id: String,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delegation {
    pub id: String,
    pub parent_session_id: String,
    #[serde(default)]
    pub child_session_id: Option<String>,
    pub title: String,
    pub task: String,
    #[serde(default)]
    pub context: Option<String>,
    pub acceptance: String,
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub model: Option<DelegationModel>,
    pub depth: i64,
    #[serde(default)]
    pub budget_usd: Option<f64>,
    #[serde(default)]
    pub cost: f64,
    pub status: DelegationStatus,
    #[serde(default)]
    pub summary: Option<String>,
    /// Error primario de la ejecución (p. ej. presupuesto superado).
    #[serde(default)]
    pub error: Option<String>,
    /// Error del aviso al padre, separado del error primario.
    #[serde(default)]
    pub delivery_error: Option<String>,
    #[serde(default)]
    pub result_delivered: bool,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreateDelegationInput {
    pub id: String,
    pub parent_session_id: String,
    pub task: String,
    pub context: Option<String>,
    pub acceptance: String,
    pub agent_id: Option<String>,
    pub model: Option<DelegationModel>,
    /// Profundidad de la sesión padre; la hija tendrá `parentDepth + 1`.
    pub parent_depth: i64,
    pub budget_usd: Option<f64>,
    /// Delegaciones del workspace para comprobar el límite de activas.
    pub existing: Option<Vec<Delegation>>,
    pub now: Option<i64>,
}

impl Default for CreateDelegationInput {
    fn default() -> Self {
        Self {
            id: String::new(),
            parent_session_id: String::new(),
            task: String::new(),
            context: None,
            acceptance: String::new(),
            agent_id: None,
            model: None,
            parent_depth: 0,
            budget_usd: None,
            existing: None,
            now: None,
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

fn clean_text(value: Option<&str>) -> String {
    value.map(str::trim).unwrap_or_default().to_string()
}

/// Título corto de la sesión hija a partir de la tarea.
pub fn delegation_title(task: &str) -> String {
    delegation_title_with_limit(task, 60)
}

pub fn delegation_title_with_limit(task: &str, max_length: usize) -> String {
    let normalized = task
        .trim()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let clipped = if normalized.chars().count() > max_length {
        let prefix: String = normalized
            .chars()
            .take(max_length.saturating_sub(1))
            .collect();
        format!("{}…", prefix.trim_end())
    } else {
        normalized
    };
    format!("Delegación · {clipped}")
}

fn is_valid_model_key(raw: &str) -> bool {
    parse_model_ref(Some(raw)).is_some()
}

fn valid_model(model: Option<&DelegationModel>) -> Result<Option<DelegationModel>, ()> {
    let Some(model) = model else {
        return Ok(None);
    };
    let provider_id = model.provider_id.trim();
    let id = model.id.trim();
    if provider_id.is_empty()
        || id.is_empty()
        || provider_id.chars().any(char::is_whitespace)
        || id.chars().any(char::is_whitespace)
    {
        return Err(());
    }
    let key = format!("{provider_id}/{id}");
    if !is_valid_model_key(&key) {
        return Err(());
    }
    let name = {
        let trimmed = model.name.trim();
        if trimmed.is_empty() {
            id.to_string()
        } else {
            trimmed.to_string()
        }
    };
    Ok(Some(DelegationModel {
        provider_id: provider_id.to_string(),
        id: id.to_string(),
        name,
    }))
}

/// Crea una delegación validada. La profundidad es `parentDepth + 1` y no puede
/// superar `MAX_DELEGATION_DEPTH`; el cupo de activas cuenta las delegaciones
/// activas del workspace (`existing`).
pub fn create_delegation(input: CreateDelegationInput) -> Result<Delegation, String> {
    let id = clean_text(Some(&input.id));
    if id.is_empty() {
        return Err("Falta el identificador de la delegación.".to_string());
    }
    let parent_session_id = clean_text(Some(&input.parent_session_id));
    if parent_session_id.is_empty() {
        return Err("La delegación necesita una sesión padre.".to_string());
    }
    let task = clean_text(Some(&input.task));
    if task.is_empty() {
        return Err("La tarea es obligatoria.".to_string());
    }
    let acceptance = clean_text(Some(&input.acceptance));
    if acceptance.is_empty() {
        return Err("El criterio de aceptación es obligatorio.".to_string());
    }
    let context = Some(clean_text(input.context.as_deref())).filter(|value| !value.is_empty());

    if input.parent_depth < 0 {
        return Err("La profundidad de la sesión padre no es válida.".to_string());
    }
    let depth = input.parent_depth + 1;
    if depth > MAX_DELEGATION_DEPTH {
        return Err(format!(
            "La profundidad máxima de delegación es {MAX_DELEGATION_DEPTH}."
        ));
    }

    let budget_usd = match input.budget_usd {
        None => None,
        Some(budget) => {
            if !budget.is_finite() || budget <= 0.0 {
                return Err("El presupuesto debe ser un número mayor que 0.".to_string());
            }
            Some(budget)
        }
    };

    let model = valid_model(input.model.as_ref())
        .map_err(|()| "El modelo destino no es válido.".to_string())?;

    let existing = input.existing.as_deref().unwrap_or(&[]);
    if active_delegations_of(existing).len() >= MAX_ACTIVE_DELEGATIONS {
        return Err(format!(
            "Ya hay {MAX_ACTIVE_DELEGATIONS} delegaciones activas en este workspace."
        ));
    }

    let now = input.now.unwrap_or_else(now_ms);
    Ok(Delegation {
        id,
        parent_session_id,
        child_session_id: None,
        title: delegation_title(&task),
        task,
        context,
        acceptance,
        agent_id: Some(clean_text(input.agent_id.as_deref()))
            .filter(|value| !value.is_empty()),
        model,
        depth,
        budget_usd,
        cost: 0.0,
        status: DelegationStatus::Running,
        summary: None,
        error: None,
        delivery_error: None,
        result_delivered: false,
        created_at: now,
        updated_at: now,
        completed_at: None,
    })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DelegationPromptInput {
    pub task: String,
    pub context: Option<String>,
    pub acceptance: String,
    pub goal: Option<String>,
    pub depth: i64,
    pub max_depth: Option<i64>,
    pub budget_usd: Option<f64>,
    pub parent_title: Option<String>,
}

/// Prompt estructurado que recibe la sesión hija.
pub fn build_delegation_prompt(input: &DelegationPromptInput) -> String {
    let max_depth = input.max_depth.unwrap_or(MAX_DELEGATION_DEPTH);
    let mut sections = vec![
        "# Delegación de tarea".to_string(),
        "Trabajas como sesión hija delegada por otra sesión del mismo workspace. Completa el encargo de forma acotada y sin salirte de su alcance.".to_string(),
    ];
    let parent = clean_text(input.parent_title.as_deref());
    if !parent.is_empty() {
        sections.push(format!("Sesión padre: «{parent}»."));
    }
    let goal_text = clean_text(input.goal.as_deref());
    if !goal_text.is_empty() {
        sections.push(format!("## Objetivo de la sesión padre\n{goal_text}"));
    }

    sections.push(format!(
        "## Tarea\n{}",
        clean_text(Some(&input.task))
    ));
    let context = clean_text(input.context.as_deref());
    sections.push(format!(
        "## Contexto\n{}",
        if context.is_empty() {
            "Sin contexto adicional. Revisa el estado actual del worktree antes de actuar."
        } else {
            context.as_str()
        }
    ));
    sections.push(format!(
        "## Criterio de aceptación\n{}",
        clean_text(Some(&input.acceptance))
    ));

    let mut limits = vec![
        "- Trabaja en el mismo worktree y contexto que la sesión padre: los ficheros y cambios son compartidos.".to_string(),
        "- No hagas commit ni push salvo que el encargo lo pida explícitamente.".to_string(),
        format!(
            "- Profundidad de esta delegación: {} de {max_depth}. No superes ese límite.",
            input.depth
        ),
    ];
    if let Some(budget_usd) = input.budget_usd {
        limits.push(format!(
            "- Presupuesto máximo: {budget_usd} USD. Si te acercas al límite, resume y para."
        ));
    }
    sections.push(format!("## Límites\n{}", limits.join("\n")));
    sections.push(
        "Al terminar, cierra con un resumen breve de los cambios realizados, las pruebas ejecutadas y los bloqueos encontrados.".to_string(),
    );
    sections.join("\n\n")
}

/// Mensaje que recibe la sesión padre cuando termina la hija.
pub fn build_delegation_result_prompt(delegation: &Delegation) -> String {
    let model = match &delegation.model {
        Some(model) => format!(
            "{} ({}/{})",
            model.name, model.provider_id, model.id
        ),
        None => "sin modelo especificado".to_string(),
    };
    let agent = delegation
        .agent_id
        .as_deref()
        .unwrap_or("sin agente especificado");
    let mut lines = vec![
        "# Resultado de delegación".to_string(),
        format!(
            "La sesión hija ha terminado con estado «{}».",
            delegation.status.as_str()
        ),
        format!("Tarea: {}", delegation.task),
        format!("Agente: {agent} · Modelo: {model}"),
        format!("Coste: {:.3} USD", delegation.cost),
        format!(
            "Sesión hija: {}",
            delegation
                .child_session_id
                .as_deref()
                .unwrap_or("sin sesión")
        ),
    ];
    if let Some(summary) = &delegation.summary {
        if !summary.is_empty() {
            lines.push(format!("## Resumen\n{summary}"));
        }
    }
    if let Some(error) = &delegation.error {
        if !error.is_empty() {
            lines.push(format!("## Error\n{error}"));
        }
    }
    lines.push(
        "Revisa el resultado, continúa con el objetivo si falta algo o integra los cambios si ya están listos. Recuerda que compartís worktree.".to_string(),
    );
    lines.join("\n\n")
}

fn find_by_id<'a>(delegations: &'a [Delegation], id: &str) -> Option<&'a Delegation> {
    delegations.iter().find(|item| item.id == id)
}

fn replace_by_id(delegations: &[Delegation], next: Delegation) -> Vec<Delegation> {
    let Some(index) = delegations.iter().position(|item| item.id == next.id) else {
        return delegations.to_vec();
    };
    let mut copy = delegations.to_vec();
    copy[index] = next;
    copy
}

/// Aplica una transición de estado. Las delegaciones terminales no se mueven;
/// si el evento no afecta a ninguna hija devuelve la misma lista.
pub fn apply_delegation_event(
    delegations: &[Delegation],
    event_type: &str,
    data: &Value,
    at: i64,
) -> Vec<Delegation> {
    let Some(session_id) = data.get("sessionID").and_then(Value::as_str) else {
        return delegations.to_vec();
    };
    let Some(index) = delegations
        .iter()
        .position(|item| item.child_session_id.as_deref() == Some(session_id))
    else {
        return delegations.to_vec();
    };
    let current = &delegations[index];
    if !is_delegation_active(current) {
        return delegations.to_vec();
    }

    match event_type {
        "session.execution.started" => {
            if current.status == DelegationStatus::Running {
                delegations.to_vec()
            } else {
                apply_delegation_patch(delegations, index, at, |next| {
                    next.status = DelegationStatus::Running;
                })
            }
        }
        "permission.asked" | "form.created" => {
            if current.status == DelegationStatus::Waiting {
                delegations.to_vec()
            } else {
                apply_delegation_patch(delegations, index, at, |next| {
                    next.status = DelegationStatus::Waiting;
                })
            }
        }
        "permission.replied" | "form.replied" | "form.cancelled" => {
            if current.status == DelegationStatus::Running {
                delegations.to_vec()
            } else {
                apply_delegation_patch(delegations, index, at, |next| {
                    next.status = DelegationStatus::Running;
                })
            }
        }
        "session.idle" | "session.execution.succeeded" => {
            apply_delegation_patch(delegations, index, at, |next| {
                next.status = DelegationStatus::Succeeded;
                next.error = None;
                next.completed_at = Some(at);
            })
        }
        "session.execution.failed" => {
            let error = data
                .get("error")
                .and_then(|error| {
                    error
                        .get("message")
                        .and_then(Value::as_str)
                        .or_else(|| error.get("name").and_then(Value::as_str))
                })
                .unwrap_or("La ejecución falló")
                .to_string();
            apply_delegation_patch(delegations, index, at, |next| {
                next.status = DelegationStatus::Failed;
                next.error = Some(error);
                next.completed_at = Some(at);
            })
        }
        "session.execution.interrupted" => {
            apply_delegation_patch(delegations, index, at, |next| {
                next.status = DelegationStatus::Failed;
                next.error = Some("La ejecución se interrumpió".to_string());
                next.completed_at = Some(at);
            })
        }
        _ => delegations.to_vec(),
    }
}

fn apply_delegation_patch(
    delegations: &[Delegation],
    index: usize,
    at: i64,
    patch: impl FnOnce(&mut Delegation),
) -> Vec<Delegation> {
    let mut next = delegations[index].clone();
    patch(&mut next);
    next.updated_at = at;
    if next.completed_at.is_none() && !is_delegation_active(&next) {
        next.completed_at = Some(at);
    }
    let mut copy = delegations.to_vec();
    copy[index] = next;
    copy
}

#[derive(Debug, Clone, PartialEq)]
pub struct FinishDelegationInput {
    pub status: DelegationStatus,
    /// `None` = campo ausente; `Some(None)` = `null`; `Some(Some(..))` = valor.
    pub summary: Option<Option<String>>,
    /// `None` = campo ausente; `Some(None)` = `null`; `Some(Some(..))` = valor.
    pub error: Option<Option<String>>,
    pub cost: Option<f64>,
    pub at: i64,
}

impl Default for FinishDelegationInput {
    fn default() -> Self {
        Self {
            status: DelegationStatus::Succeeded,
            summary: None,
            error: None,
            cost: None,
            at: 0,
        }
    }
}

/// Cierra una delegación activa con su resultado; no toca terminales.
pub fn finish_delegation(
    delegations: &[Delegation],
    id: &str,
    input: &FinishDelegationInput,
) -> Vec<Delegation> {
    let Some(current) = find_by_id(delegations, id) else {
        return delegations.to_vec();
    };
    if !is_delegation_active(current) {
        return delegations.to_vec();
    }
    let cost = match input.cost {
        Some(cost) if cost.is_finite() && cost >= 0.0 => cost,
        _ => current.cost,
    };
    let summary = match &input.summary {
        Some(value) => value.clone(),
        None => current.summary.clone(),
    };
    let error = match &input.error {
        Some(value) => value.clone(),
        None if input.status == DelegationStatus::Succeeded => None,
        None => current.error.clone(),
    };
    replace_by_id(
        delegations,
        Delegation {
            status: input.status,
            summary,
            error,
            cost,
            completed_at: Some(input.at),
            updated_at: input.at,
            ..current.clone()
        },
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetDelegationDeliveryInput {
    pub delivered: bool,
    pub error: Option<String>,
    pub at: i64,
}

/// Registra el desenlace del aviso al padre. El error primario (`error`) nunca
/// se pisa: el fallo de entrega vive en `deliveryError`, que se limpia al
/// entregar correctamente.
pub fn set_delegation_delivery(
    delegations: &[Delegation],
    id: &str,
    input: &SetDelegationDeliveryInput,
) -> Vec<Delegation> {
    let Some(current) = find_by_id(delegations, id) else {
        return delegations.to_vec();
    };
    let delivery_error = if input.delivered {
        None
    } else {
        input
            .error
            .clone()
            .or_else(|| current.delivery_error.clone())
    };
    if current.result_delivered == input.delivered && current.delivery_error == delivery_error {
        return delegations.to_vec();
    }
    replace_by_id(
        delegations,
        Delegation {
            result_delivered: input.delivered,
            delivery_error,
            updated_at: input.at,
            ..current.clone()
        },
    )
}

/// Actualiza el coste observado por `session.usage.updated` sin cerrar la hija.
pub fn update_delegation_cost(
    delegations: &[Delegation],
    child_session_id: &str,
    cost: f64,
    at: i64,
) -> Vec<Delegation> {
    if !cost.is_finite() || cost < 0.0 {
        return delegations.to_vec();
    }
    let Some(index) = delegations
        .iter()
        .position(|item| item.child_session_id.as_deref() == Some(child_session_id))
    else {
        return delegations.to_vec();
    };
    let current = &delegations[index];
    if current.cost == cost {
        return delegations.to_vec();
    }
    let mut copy = delegations.to_vec();
    copy[index] = Delegation {
        cost,
        updated_at: at,
        ..current.clone()
    };
    copy
}

/// Adjunta la sesión hija recién creada a la delegación.
pub fn attach_delegation_child(
    delegations: &[Delegation],
    id: &str,
    child_session_id: &str,
    at: i64,
) -> Vec<Delegation> {
    let Some(current) = find_by_id(delegations, id) else {
        return delegations.to_vec();
    };
    replace_by_id(
        delegations,
        Delegation {
            child_session_id: Some(child_session_id.to_string()),
            updated_at: at,
            ..current.clone()
        },
    )
}

/// Profundidad de una sesión: la de su delegación si es hija, o 0.
pub fn delegation_depth_for_session(delegations: &[Delegation], session_id: &str) -> i64 {
    let mut depth = 0;
    for item in delegations {
        if item.child_session_id.as_deref() == Some(session_id) && item.depth > depth {
            depth = item.depth;
        }
    }
    depth
}

/// Delegaciones hijas directas de una sesión.
pub fn delegations_for_parent(delegations: &[Delegation], session_id: &str) -> Vec<Delegation> {
    delegations
        .iter()
        .filter(|item| item.parent_session_id == session_id)
        .cloned()
        .collect()
}

/// Delegaciones cuya sesión hija es la indicada.
pub fn delegations_for_child(delegations: &[Delegation], session_id: &str) -> Vec<Delegation> {
    delegations
        .iter()
        .filter(|item| item.child_session_id.as_deref() == Some(session_id))
        .cloned()
        .collect()
}

/// Hijas directas y descendientes de una sesión (sin duplicados).
pub fn delegations_for_session_tree(
    delegations: &[Delegation],
    session_id: &str,
) -> Vec<Delegation> {
    let mut reachable: HashSet<String> = HashSet::from([session_id.to_string()]);
    let mut included: HashSet<String> = HashSet::new();
    let mut grew = true;
    while grew {
        grew = false;
        for item in delegations {
            if included.contains(&item.id) || !reachable.contains(&item.parent_session_id) {
                continue;
            }
            included.insert(item.id.clone());
            reachable.insert(item.id.clone());
            if let Some(child) = &item.child_session_id {
                reachable.insert(child.clone());
            }
            grew = true;
        }
    }
    delegations
        .iter()
        .filter(|item| included.contains(&item.id))
        .cloned()
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelegationUsage {
    #[serde(rename = "sessionID")]
    pub session_id: String,
    pub cost: f64,
}

/// Evento de uso del servidor con el coste acumulado del hijo, si es válido.
pub fn parse_usage_event(event_type: &str, data: &Value) -> Option<DelegationUsage> {
    if event_type != "session.usage.updated" {
        return None;
    }
    let session_id = data.get("sessionID").and_then(Value::as_str)?;
    let cost = data.get("cost").and_then(Value::as_f64)?;
    if !cost.is_finite() {
        return None;
    }
    Some(DelegationUsage {
        session_id: session_id.to_string(),
        cost,
    })
}

const SERIAL_VERSION: u32 = 1;

#[derive(Serialize)]
struct DelegationsEnvelope<'a> {
    version: u32,
    delegations: &'a [Delegation],
}

pub fn serialize_delegations(delegations: &[Delegation]) -> String {
    serde_json::to_string(&DelegationsEnvelope {
        version: SERIAL_VERSION,
        delegations,
    })
    .unwrap_or_default()
}

fn string_or_null(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_string)
}

fn number_or(value: Option<&Value>, fallback: i64) -> i64 {
    value
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
        .map(|number| number as i64)
        .unwrap_or(fallback)
}

fn number_or_f64(value: Option<&Value>, fallback: f64) -> f64 {
    value
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
        .unwrap_or(fallback)
}

fn normalize_delegation(value: &Value) -> Option<Delegation> {
    let item = value.as_object()?;
    let id = item.get("id")?.as_str()?;
    let parent_session_id = item.get("parentSessionId")?.as_str()?;
    let task = item.get("task")?.as_str()?;
    let acceptance = item.get("acceptance")?.as_str()?;
    let status = DelegationStatus::parse(item.get("status")?.as_str()?)?;

    let model = item.get("model").and_then(Value::as_object).and_then(|record| {
        let provider_id = string_or_null(record.get("providerID")).unwrap_or_default();
        let model_id = string_or_null(record.get("id")).unwrap_or_default();
        if provider_id.is_empty() || model_id.is_empty() {
            return None;
        }
        if !is_valid_model_key(&format!("{provider_id}/{model_id}")) {
            return None;
        }
        let name = string_or_null(record.get("name")).unwrap_or_else(|| model_id.clone());
        Some(DelegationModel {
            provider_id,
            id: model_id,
            name,
        })
    });

    let budget_usd = item
        .get("budgetUsd")
        .and_then(Value::as_f64)
        .filter(|budget| budget.is_finite() && *budget > 0.0);
    let completed_at = item.get("completedAt").and_then(|value| match value {
        Value::Number(_) => value
            .as_f64()
            .filter(|number| number.is_finite())
            .map(|number| number as i64),
        _ => None,
    });
    let created_at = number_or(item.get("createdAt"), 0);
    let depth = item
        .get("depth")
        .and_then(Value::as_f64)
        .filter(|depth| depth.is_finite() && depth.fract() == 0.0 && *depth >= 0.0)
        .map(|depth| depth as i64)
        .unwrap_or(1);

    Some(Delegation {
        id: id.to_string(),
        parent_session_id: parent_session_id.to_string(),
        child_session_id: string_or_null(item.get("childSessionId")),
        title: string_or_null(item.get("title")).unwrap_or_else(|| delegation_title(task)),
        task: task.to_string(),
        context: string_or_null(item.get("context")),
        acceptance: acceptance.to_string(),
        agent_id: string_or_null(item.get("agentId")),
        model,
        depth,
        budget_usd,
        cost: number_or_f64(item.get("cost"), 0.0).max(0.0),
        status,
        summary: string_or_null(item.get("summary")),
        error: string_or_null(item.get("error")),
        delivery_error: string_or_null(item.get("deliveryError")),
        result_delivered: matches!(item.get("resultDelivered"), Some(Value::Bool(true))),
        created_at,
        updated_at: number_or(item.get("updatedAt"), created_at),
        completed_at,
    })
}

/// Lee la lista persistida; tolera JSON roto o entradas corruptas.
pub fn parse_delegations(raw: Option<&str>) -> Vec<Delegation> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    if raw.is_empty() {
        return Vec::new();
    }
    let Ok(payload) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let list: Vec<&Value> = if let Some(list) = payload.as_array() {
        list.iter().collect()
    } else if let Some(object) = payload.as_object() {
        let version_ok = object
            .get("version")
            .and_then(Value::as_f64)
            .is_some_and(|version| version == SERIAL_VERSION as f64);
        if !version_ok {
            return Vec::new();
        }
        match object.get("delegations").and_then(Value::as_array) {
            Some(list) => list.iter().collect(),
            None => return Vec::new(),
        }
    } else {
        return Vec::new();
    };
    list.into_iter()
        .filter_map(normalize_delegation)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base_input() -> CreateDelegationInput {
        CreateDelegationInput {
            id: "del-1".into(),
            parent_session_id: "parent".into(),
            task: "Añade validación al formulario".into(),
            context: Some("Solo los campos de alta".into()),
            acceptance: "Validación cubierta por tests".into(),
            agent_id: Some("build".into()),
            model: Some(DelegationModel {
                provider_id: "openai".into(),
                id: "gpt".into(),
                name: "GPT".into(),
            }),
            parent_depth: 0,
            budget_usd: Some(0.5),
            now: Some(1000),
            ..Default::default()
        }
    }

    fn make_delegation_with(overrides: CreateDelegationInput) -> Delegation {
        create_delegation(overrides).expect("delegación válida")
    }

    fn make_delegation() -> Delegation {
        make_delegation_with(base_input())
    }

    fn with_child(id: &str, child: &str) -> Delegation {
        let mut delegation = make_delegation_with(CreateDelegationInput {
            id: id.into(),
            ..base_input()
        });
        delegation.child_session_id = Some(child.into());
        delegation
    }

    #[test]
    fn crea_delegacion_con_contrato_explicito_y_valores_por_defecto() {
        let delegation = make_delegation_with(CreateDelegationInput {
            context: Some("   ".into()),
            budget_usd: None,
            agent_id: Some("  ".into()),
            ..base_input()
        });
        assert_eq!(delegation.id, "del-1");
        assert_eq!(delegation.parent_session_id, "parent");
        assert_eq!(delegation.child_session_id, None);
        assert_eq!(delegation.title, "Delegación · Añade validación al formulario");
        assert_eq!(delegation.task, "Añade validación al formulario");
        assert_eq!(delegation.context, None);
        assert_eq!(delegation.acceptance, "Validación cubierta por tests");
        assert_eq!(delegation.agent_id, None);
        assert_eq!(
            delegation.model,
            Some(DelegationModel {
                provider_id: "openai".into(),
                id: "gpt".into(),
                name: "GPT".into(),
            })
        );
        assert_eq!(delegation.depth, 1);
        assert_eq!(delegation.budget_usd, None);
        assert_eq!(delegation.cost, 0.0);
        assert_eq!(delegation.status, DelegationStatus::Running);
        assert_eq!(delegation.summary, None);
        assert_eq!(delegation.error, None);
        assert_eq!(delegation.delivery_error, None);
        assert!(!delegation.result_delivered);
        assert_eq!(delegation.created_at, 1000);
        assert_eq!(delegation.updated_at, 1000);
        assert_eq!(delegation.completed_at, None);
    }

    #[test]
    fn exige_tarea_aceptacion_sesion_padre_e_identificador() {
        assert_eq!(
            create_delegation(CreateDelegationInput {
                task: "   ".into(),
                ..base_input()
            }),
            Err("La tarea es obligatoria.".to_string())
        );
        assert_eq!(
            create_delegation(CreateDelegationInput {
                acceptance: String::new(),
                ..base_input()
            }),
            Err("El criterio de aceptación es obligatorio.".to_string())
        );
        assert_eq!(
            create_delegation(CreateDelegationInput {
                parent_session_id: String::new(),
                ..base_input()
            }),
            Err("La delegación necesita una sesión padre.".to_string())
        );
        assert_eq!(
            create_delegation(CreateDelegationInput {
                id: " ".into(),
                ..base_input()
            }),
            Err("Falta el identificador de la delegación.".to_string())
        );
    }

    #[test]
    fn valida_presupuesto_y_modelo_destino() {
        for budget in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                create_delegation(CreateDelegationInput {
                    budget_usd: Some(budget),
                    ..base_input()
                }),
                Err("El presupuesto debe ser un número mayor que 0.".to_string())
            );
        }
        assert_eq!(
            create_delegation(CreateDelegationInput {
                model: Some(DelegationModel {
                    provider_id: "openai".into(),
                    id: String::new(),
                    name: "X".into(),
                }),
                ..base_input()
            }),
            Err("El modelo destino no es válido.".to_string())
        );
        assert_eq!(
            create_delegation(CreateDelegationInput {
                model: Some(DelegationModel {
                    provider_id: "con espacio".into(),
                    id: "gpt".into(),
                    name: "X".into(),
                }),
                ..base_input()
            }),
            Err("El modelo destino no es válido.".to_string())
        );
        let delegation = make_delegation_with(CreateDelegationInput {
            model: Some(DelegationModel {
                provider_id: "sin".into(),
                id: "slash".into(),
                name: "X".into(),
            }),
            ..base_input()
        });
        assert_eq!(
            delegation.model,
            Some(DelegationModel {
                provider_id: "sin".into(),
                id: "slash".into(),
                name: "X".into(),
            })
        );
    }

    #[test]
    fn calcula_depth_y_respeta_max_delegation_depth() {
        let delegation = make_delegation_with(CreateDelegationInput {
            parent_depth: 1,
            ..base_input()
        });
        assert_eq!(delegation.depth, MAX_DELEGATION_DEPTH);
        assert_eq!(
            create_delegation(CreateDelegationInput {
                parent_depth: MAX_DELEGATION_DEPTH,
                ..base_input()
            }),
            Err(format!(
                "La profundidad máxima de delegación es {MAX_DELEGATION_DEPTH}."
            ))
        );
        assert_eq!(
            create_delegation(CreateDelegationInput {
                parent_depth: -1,
                ..base_input()
            }),
            Err("La profundidad de la sesión padre no es válida.".to_string())
        );
    }

    #[test]
    fn limita_delegaciones_activas_por_workspace() {
        let active: Vec<Delegation> = (0..MAX_ACTIVE_DELEGATIONS)
            .map(|index| {
                make_delegation_with(CreateDelegationInput {
                    id: format!("del-{index}"),
                    parent_session_id: format!("otro-{index}"),
                    ..base_input()
                })
            })
            .collect();
        assert_eq!(
            create_delegation(CreateDelegationInput {
                existing: Some(active.clone()),
                ..base_input()
            }),
            Err(format!(
                "Ya hay {MAX_ACTIVE_DELEGATIONS} delegaciones activas en este workspace."
            ))
        );
        let finished: Vec<Delegation> = active
            .iter()
            .enumerate()
            .map(|(index, item)| {
                if index == 0 {
                    Delegation {
                        status: DelegationStatus::Succeeded,
                        ..item.clone()
                    }
                } else {
                    item.clone()
                }
            })
            .collect();
        assert!(
            create_delegation(CreateDelegationInput {
                existing: Some(finished),
                ..base_input()
            })
            .is_ok()
        );
        let mut waiting = active[0].clone();
        waiting.status = DelegationStatus::Waiting;
        let mut mixed = vec![waiting];
        mixed.extend_from_slice(&active[1..]);
        assert_eq!(
            create_delegation(CreateDelegationInput {
                existing: Some(mixed),
                ..base_input()
            }),
            Err(format!(
                "Ya hay {MAX_ACTIVE_DELEGATIONS} delegaciones activas en este workspace."
            ))
        );
    }

    #[test]
    fn recorta_el_titulo_de_la_tarea() {
        let delegation = make_delegation_with(CreateDelegationInput {
            task: "x".repeat(120),
            ..base_input()
        });
        assert!(delegation.title.chars().count() < 90);
        assert!(delegation.title.ends_with('…'));
    }

    #[test]
    fn prompt_de_la_hija_incluye_secciones_limites_y_cierre() {
        let prompt = build_delegation_prompt(&DelegationPromptInput {
            task: "Añade tests de delegación".into(),
            context: Some("Módulo de dominio puro".into()),
            acceptance: "Tests en verde sin romper los existentes".into(),
            goal: Some("MVP de delegación".into()),
            depth: 1,
            max_depth: Some(2),
            budget_usd: Some(1.5),
            parent_title: Some("Sesión principal".into()),
        });
        assert!(prompt.contains("## Tarea\nAñade tests de delegación"));
        assert!(prompt.contains("## Contexto\nMódulo de dominio puro"));
        assert!(prompt.contains("## Criterio de aceptación\nTests en verde sin romper los existentes"));
        assert!(prompt.contains("## Límites"));
        assert!(prompt.contains("mismo worktree y contexto"));
        assert!(prompt.contains("No hagas commit ni push"));
        assert!(prompt.contains("Profundidad de esta delegación: 1 de 2"));
        assert!(prompt.contains("Presupuesto máximo: 1.5 USD"));
        assert!(prompt.contains("## Objetivo de la sesión padre\nMVP de delegación"));
        assert!(prompt.contains("Sesión padre: «Sesión principal»"));
        assert!(prompt.contains(
            "resumen breve de los cambios realizados, las pruebas ejecutadas y los bloqueos"
        ));
    }

    #[test]
    fn prompt_sin_contexto_ni_presupuesto_sigue_claro() {
        let prompt = build_delegation_prompt(&DelegationPromptInput {
            task: "Revisa el diff".into(),
            context: None,
            acceptance: "Sin hallazgos pendientes".into(),
            goal: None,
            depth: 2,
            max_depth: Some(2),
            budget_usd: None,
            parent_title: None,
        });
        assert!(prompt.contains("Sin contexto adicional"));
        assert!(!prompt.contains("Presupuesto máximo"));
        assert!(!prompt.contains("## Objetivo de la sesión padre"));
        assert!(prompt.contains("Profundidad de esta delegación: 2 de 2"));
    }

    #[test]
    fn resultado_al_padre_incluye_estado_agente_modelo_coste_y_resumen() {
        let delegation = Delegation {
            status: DelegationStatus::Succeeded,
            summary: Some("Implementado y probado.".into()),
            cost: 0.1234,
            ..with_child("del-1", "child-1")
        };
        let prompt = build_delegation_result_prompt(&delegation);
        assert!(prompt.contains("# Resultado de delegación"));
        assert!(prompt.contains("estado «succeeded»"));
        assert!(prompt.contains("Agente: build · Modelo: GPT (openai/gpt)"));
        assert!(prompt.contains("Coste: 0.123 USD"));
        assert!(prompt.contains("Sesión hija: child-1"));
        assert!(prompt.contains("## Resumen\nImplementado y probado."));
        assert!(prompt.contains("continúa con el objetivo"));
        assert!(prompt.contains("integra los cambios"));
    }

    #[test]
    fn resultado_fallido_indica_el_error() {
        let delegation = Delegation {
            status: DelegationStatus::Failed,
            error: Some("La ejecución falló".into()),
            model: None,
            agent_id: None,
            ..with_child("del-2", "child-2")
        };
        let prompt = build_delegation_result_prompt(&delegation);
        assert!(prompt.contains("estado «failed»"));
        assert!(prompt.contains("## Error\nLa ejecución falló"));
        assert!(prompt.contains("Agente: sin agente especificado · Modelo: sin modelo especificado"));
    }

    #[test]
    fn apply_event_mueve_running_waiting_terminal_e_ignora_terminales() {
        let list = vec![with_child("del-1", "child-1")];
        let list = apply_delegation_event(
            &list,
            "permission.asked",
            &json!({ "sessionID": "child-1" }),
            2,
        );
        assert_eq!(list[0].status, DelegationStatus::Waiting);
        assert_eq!(list[0].updated_at, 2);
        let list = apply_delegation_event(
            &list,
            "form.replied",
            &json!({ "sessionID": "child-1" }),
            3,
        );
        assert_eq!(list[0].status, DelegationStatus::Running);
        let list = apply_delegation_event(
            &list,
            "session.execution.failed",
            &json!({
                "sessionID": "child-1",
                "error": { "message": "boom" }
            }),
            4,
        );
        assert_eq!(list[0].status, DelegationStatus::Failed);
        assert_eq!(list[0].error.as_deref(), Some("boom"));
        assert_eq!(list[0].completed_at, Some(4));
        let after = apply_delegation_event(
            &list,
            "session.idle",
            &json!({ "sessionID": "child-1" }),
            5,
        );
        assert_eq!(after, list);
    }

    #[test]
    fn apply_event_cierra_en_exito_interrupcion_y_tolera_eventos_ajenos() {
        let list = vec![
            with_child("del-1", "child-1"),
            with_child("del-2", "child-2"),
        ];
        let success = apply_delegation_event(
            &list,
            "session.idle",
            &json!({ "sessionID": "child-1" }),
            10,
        );
        assert_eq!(success[0].status, DelegationStatus::Succeeded);
        assert_eq!(success[0].error, None);
        assert_eq!(success[0].completed_at, Some(10));
        assert_eq!(success[1].status, DelegationStatus::Running);
        let interrupted = apply_delegation_event(
            &list,
            "session.execution.interrupted",
            &json!({ "sessionID": "child-2" }),
            11,
        );
        assert_eq!(interrupted[1].status, DelegationStatus::Failed);
        assert_eq!(
            interrupted[1].error.as_deref(),
            Some("La ejecución se interrumpió")
        );
        assert_eq!(
            apply_delegation_event(
                &list,
                "session.idle",
                &json!({ "sessionID": "otra" }),
                12
            ),
            list
        );
        assert_eq!(
            apply_delegation_event(&list, "session.idle", &json!({}), 12),
            list
        );
        // started no cambia si ya corre; waiting es idempotente.
        assert_eq!(
            apply_delegation_event(
                &list,
                "session.execution.started",
                &json!({ "sessionID": "child-1" }),
                13
            ),
            list
        );
        let waiting = apply_delegation_event(
            &list,
            "permission.asked",
            &json!({ "sessionID": "child-1" }),
            14,
        );
        assert_eq!(
            apply_delegation_event(
                &waiting,
                "permission.asked",
                &json!({ "sessionID": "child-1" }),
                15
            ),
            waiting
        );
        let failed_default = apply_delegation_event(
            &list,
            "session.execution.failed",
            &json!({ "sessionID": "child-1" }),
            16,
        );
        assert_eq!(
            failed_default[0].error.as_deref(),
            Some("La ejecución falló")
        );
        let failed_name = apply_delegation_event(
            &list,
            "session.execution.failed",
            &json!({ "sessionID": "child-1", "error": { "name": "ErrorX" } }),
            17,
        );
        assert_eq!(failed_name[0].error.as_deref(), Some("ErrorX"));
    }

    #[test]
    fn finish_entrega_coste_y_adjuntar_hija() {
        let base = vec![make_delegation()];
        let attached = attach_delegation_child(&base, "del-1", "child-1", 2);
        assert_eq!(attached[0].child_session_id.as_deref(), Some("child-1"));
        assert_eq!(
            attach_delegation_child(&base, "desconocida", "child-1", 2),
            base
        );

        let list = update_delegation_cost(&attached, "child-1", 0.25, 3);
        assert_eq!(list[0].cost, 0.25);
        assert_eq!(update_delegation_cost(&list, "child-1", 0.25, 4), list);
        assert_eq!(update_delegation_cost(&list, "child-1", -1.0, 4), list);
        assert_eq!(update_delegation_cost(&list, "child-1", f64::NAN, 4), list);
        assert_eq!(update_delegation_cost(&list, "otra", 0.3, 4), list);

        let list = finish_delegation(
            &list,
            "del-1",
            &FinishDelegationInput {
                status: DelegationStatus::Succeeded,
                summary: Some(Some("hecho".into())),
                cost: Some(0.4),
                at: 5,
                ..Default::default()
            },
        );
        assert_eq!(list[0].status, DelegationStatus::Succeeded);
        assert_eq!(list[0].summary.as_deref(), Some("hecho"));
        assert_eq!(list[0].cost, 0.4);
        assert_eq!(list[0].completed_at, Some(5));
        assert_eq!(list[0].error, None);
        assert_eq!(
            finish_delegation(
                &list,
                "del-1",
                &FinishDelegationInput {
                    status: DelegationStatus::Cancelled,
                    at: 6,
                    ..Default::default()
                }
            ),
            list
        );
        assert_eq!(
            finish_delegation(
                &list,
                "inexistente",
                &FinishDelegationInput {
                    status: DelegationStatus::Cancelled,
                    at: 6,
                    ..Default::default()
                }
            ),
            list
        );

        let failed_delivery = set_delegation_delivery(
            &list,
            "del-1",
            &SetDelegationDeliveryInput {
                delivered: false,
                error: Some("sin red".into()),
                at: 7,
            },
        );
        assert!(!failed_delivery[0].result_delivered);
        assert_eq!(failed_delivery[0].error, None);
        assert_eq!(failed_delivery[0].delivery_error.as_deref(), Some("sin red"));
        assert_eq!(
            set_delegation_delivery(
                &failed_delivery,
                "desconocida",
                &SetDelegationDeliveryInput {
                    delivered: true,
                    error: None,
                    at: 7
                }
            ),
            failed_delivery
        );
        let delivered = set_delegation_delivery(
            &failed_delivery,
            "del-1",
            &SetDelegationDeliveryInput {
                delivered: true,
                error: None,
                at: 8,
            },
        );
        assert!(delivered[0].result_delivered);
        assert_eq!(delivered[0].error, None);
        assert_eq!(delivered[0].delivery_error, None);
        // Ya entregada: no cambia nada.
        assert_eq!(
            set_delegation_delivery(
                &delivered,
                "del-1",
                &SetDelegationDeliveryInput {
                    delivered: true,
                    error: None,
                    at: 9
                }
            ),
            delivered
        );

        let failed = finish_delegation(
            &[make_delegation_with(CreateDelegationInput {
                id: "del-3".into(),
                ..base_input()
            })],
            "del-3",
            &FinishDelegationInput {
                status: DelegationStatus::Failed,
                error: Some(Some("fallo real".into())),
                at: 9,
                ..Default::default()
            },
        );
        let failed_delivery_too = set_delegation_delivery(
            &failed,
            "del-3",
            &SetDelegationDeliveryInput {
                delivered: false,
                error: Some("No se pudo avisar al padre: sin red".into()),
                at: 10,
            },
        );
        assert!(!failed_delivery_too[0].result_delivered);
        assert_eq!(failed_delivery_too[0].error.as_deref(), Some("fallo real"));
        assert_eq!(
            failed_delivery_too[0].delivery_error.as_deref(),
            Some("No se pudo avisar al padre: sin red")
        );
        let failed_delivered = set_delegation_delivery(
            &failed_delivery_too,
            "del-3",
            &SetDelegationDeliveryInput {
                delivered: true,
                error: None,
                at: 11,
            },
        );
        assert!(failed_delivered[0].result_delivered);
        assert_eq!(failed_delivered[0].error.as_deref(), Some("fallo real"));
        assert_eq!(failed_delivered[0].delivery_error, None);
    }

    #[test]
    fn finish_respeta_summary_y_error_ausentes_o_nulos() {
        let base = vec![Delegation {
            summary: Some("previo".into()),
            error: Some("error previo".into()),
            ..make_delegation()
        }];
        let omitted = finish_delegation(
            &base,
            "del-1",
            &FinishDelegationInput {
                status: DelegationStatus::Failed,
                at: 2,
                ..Default::default()
            },
        );
        assert_eq!(omitted[0].summary.as_deref(), Some("previo"));
        assert_eq!(omitted[0].error.as_deref(), Some("error previo"));
        let cleared = finish_delegation(
            &base,
            "del-1",
            &FinishDelegationInput {
                status: DelegationStatus::Failed,
                summary: Some(None),
                error: Some(None),
                at: 2,
                ..Default::default()
            },
        );
        assert_eq!(cleared[0].summary, None);
        assert_eq!(cleared[0].error, None);
        let succeeded = finish_delegation(
            &base,
            "del-1",
            &FinishDelegationInput {
                status: DelegationStatus::Succeeded,
                at: 2,
                ..Default::default()
            },
        );
        assert_eq!(succeeded[0].error, None);
        // Coste negativo o no finito conserva el anterior.
        let invalid_cost = finish_delegation(
            &base,
            "del-1",
            &FinishDelegationInput {
                status: DelegationStatus::Succeeded,
                cost: Some(-1.0),
                at: 2,
                ..Default::default()
            },
        );
        assert_eq!(invalid_cost[0].cost, base[0].cost);
    }

    #[test]
    fn coste_se_actualiza_incluso_si_delegacion_ya_cerro() {
        let list = finish_delegation(
            &[Delegation {
                child_session_id: Some("child-1".into()),
                ..make_delegation()
            }],
            "del-1",
            &FinishDelegationInput {
                status: DelegationStatus::Failed,
                error: Some(Some("presupuesto".into())),
                at: 2,
                ..Default::default()
            },
        );
        assert_eq!(list[0].status, DelegationStatus::Failed);
        let updated = update_delegation_cost(&list, "child-1", 2.0, 3);
        assert_eq!(updated[0].cost, 2.0);
    }

    #[test]
    fn filtros_por_padre_hija_arbol_y_profundidad() {
        let root = with_child("del-1", "child-1");
        let grand = Delegation {
            child_session_id: Some("grand-1".into()),
            depth: 2,
            ..make_delegation_with(CreateDelegationInput {
                id: "del-2".into(),
                parent_session_id: "child-1".into(),
                parent_depth: 1,
                ..base_input()
            })
        };
        let sibling = with_child("del-3", "child-2");
        let all = vec![root, grand, sibling];

        let ids = |list: Vec<Delegation>| -> Vec<String> {
            list.into_iter().map(|item| item.id).collect()
        };
        assert_eq!(ids(delegations_for_parent(&all, "parent")), ["del-1", "del-3"]);
        assert_eq!(ids(delegations_for_child(&all, "child-1")), ["del-1"]);
        assert_eq!(
            ids(delegations_for_session_tree(&all, "parent")),
            ["del-1", "del-2", "del-3"]
        );
        assert_eq!(
            ids(delegations_for_session_tree(&all, "child-1")),
            ["del-2"]
        );
        assert_eq!(delegation_depth_for_session(&all, "parent"), 0);
        assert_eq!(delegation_depth_for_session(&all, "child-1"), 1);
        assert_eq!(delegation_depth_for_session(&all, "grand-1"), 2);
    }

    #[test]
    fn parse_usage_event_valida_payload() {
        assert_eq!(
            parse_usage_event(
                "session.usage.updated",
                &json!({ "sessionID": "child-1", "cost": 0.3 })
            ),
            Some(DelegationUsage {
                session_id: "child-1".into(),
                cost: 0.3,
            })
        );
        assert_eq!(
            parse_usage_event(
                "session.idle",
                &json!({ "sessionID": "child-1", "cost": 1 })
            ),
            None
        );
        assert_eq!(
            parse_usage_event(
                "session.usage.updated",
                &json!({ "sessionID": "child-1", "cost": "x" })
            ),
            None
        );
        assert_eq!(
            parse_usage_event("session.usage.updated", &json!({ "cost": 1 })),
            None
        );
    }

    #[test]
    fn serializa_y_recupera_la_lista_completa() {
        let finished = finish_delegation(
            &[with_child("del-1", "child-1")],
            "del-1",
            &FinishDelegationInput {
                status: DelegationStatus::Succeeded,
                summary: Some(Some("listo".into())),
                cost: Some(0.2),
                at: 5,
                ..Default::default()
            },
        )
        .remove(0);
        let second = Delegation {
            status: DelegationStatus::Failed,
            error: Some("x".into()),
            delivery_error: Some("aviso pendiente".into()),
            result_delivered: false,
            ..with_child("del-2", "child-2")
        };
        let list = vec![finished, second];
        assert_eq!(
            parse_delegations(Some(&serialize_delegations(&list))),
            list
        );
    }

    #[test]
    fn tolera_json_corrupto_version_desconocida_y_entradas_invalidas() {
        assert!(parse_delegations(None).is_empty());
        assert!(parse_delegations(Some("nope")).is_empty());
        assert!(parse_delegations(Some(&json!({ "version": 99, "delegations": [] }).to_string())).is_empty());
        assert!(parse_delegations(Some(&json!({ "version": 1, "delegations": "x" }).to_string())).is_empty());
        let raw = json!({
            "version": 1,
            "delegations": [
                null,
                { "id": "roto" },
                {
                    "id": "ok",
                    "parentSessionId": "parent",
                    "task": "Tarea válida",
                    "acceptance": "Criterio",
                    "status": "running",
                    "childSessionId": 123,
                    "model": { "providerID": "openai", "id": "" },
                    "budgetUsd": -3,
                    "cost": "mucho",
                    "depth": -1
                }
            ]
        });
        let parsed = parse_delegations(Some(&raw.to_string()));
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, "ok");
        assert_eq!(parsed[0].child_session_id, None);
        assert_eq!(parsed[0].model, None);
        assert_eq!(parsed[0].budget_usd, None);
        assert_eq!(parsed[0].cost, 0.0);
        assert_eq!(parsed[0].depth, 1);
        assert_eq!(parsed[0].delivery_error, None);
        assert_eq!(parsed[0].title, "Delegación · Tarea válida");
    }

    #[test]
    fn normaliza_campos_sueltos_y_acepta_lista_directa() {
        let list = vec![make_delegation()];
        assert_eq!(
            parse_delegations(Some(&serde_json::to_string(&list).unwrap())),
            list
        );

        let raw = json!({
            "id": "del-x",
            "parentSessionId": "p",
            "task": "  tarea   con   espacios ",
            "acceptance": "a",
            "status": "cancelled",
            "model": { "providerID": "openai", "id": "gpt", "name": 7 },
            "budgetUsd": 2,
            "cost": -5,
            "depth": 1.5,
            "createdAt": "ayer",
            "updatedAt": 42,
            "completedAt": 100,
            "resultDelivered": "true"
        });
        let parsed = parse_delegations(Some(
            &serde_json::to_string(&vec![raw]).unwrap(),
        ));
        assert_eq!(parsed.len(), 1);
        let item = &parsed[0];
        assert_eq!(item.title, "Delegación · tarea con espacios");
        assert_eq!(item.model.as_ref().unwrap().name, "gpt");
        assert_eq!(item.budget_usd, Some(2.0));
        assert_eq!(item.cost, 0.0);
        assert_eq!(item.depth, 1);
        assert_eq!(item.created_at, 0);
        assert_eq!(item.updated_at, 42);
        assert_eq!(item.completed_at, Some(100));
        assert!(!item.result_delivered);
    }
}
