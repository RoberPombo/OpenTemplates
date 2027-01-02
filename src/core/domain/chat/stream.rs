//! Reducer puro del streaming de chat, portado de
//! `OpenConfApp/src/domain/chat/stream.ts`.
//!
//! Traduce los eventos del servidor opencode a transiciones de estado. Sin
//! React ni cliente HTTP; testeable con secuencias. `reload` indica que la UI
//! debe recargar los mensajes y limpiar el streaming al terminar.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::agent_todos::{AgentTodo, to_agent_todos};
use super::selection::{
    AgentOption, ModelOption, ModelRef, effective_variant, model_key, resolve_agent_choice,
    resolve_model_choice,
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamPart {
    pub id: String,
    pub text: String,
    pub reasoning: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatStreamState {
    pub streaming: Vec<StreamPart>,
    pub busy: bool,
    pub live_tools: usize,
    pub branch: Option<String>,
    pub model_choice: String,
    pub agent_choice: String,
    pub variant: String,
    pub applied_model: String,
    pub applied_agent: String,
    pub error: Option<String>,
    /// Última lista confirmada de `todowrite` en este turno.
    pub todos: Option<Vec<AgentTodo>>,
    /// Id de herramienta cuyo nombre es `todowrite`, visto en `input.started`.
    pub todo_tool_names: BTreeMap<String, String>,
    /// Entrada de `todowrite` vista en `called`, pendiente de `success`.
    pub pending_todos: BTreeMap<String, Vec<AgentTodo>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChatEvent {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub data: Value,
}

impl ChatEvent {
    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            data: Value::Null,
        }
    }

    pub fn with_data(kind: impl Into<String>, data: Value) -> Self {
        Self {
            kind: kind.into(),
            data,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatStreamInit {
    pub branch: Option<String>,
    pub model_choice: String,
    pub agent_choice: String,
    pub variant: String,
}

pub fn initial_chat_stream_state(init: ChatStreamInit) -> ChatStreamState {
    ChatStreamState {
        streaming: Vec::new(),
        busy: false,
        live_tools: 0,
        branch: init.branch,
        model_choice: init.model_choice,
        agent_choice: init.agent_choice,
        variant: init.variant,
        applied_model: String::new(),
        applied_agent: String::new(),
        error: None,
        todos: None,
        todo_tool_names: BTreeMap::new(),
        pending_todos: BTreeMap::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeltaKind {
    Text,
    Reasoning,
}

fn append_delta(
    streaming: &[StreamPart],
    id: &str,
    delta: &str,
    kind: DeltaKind,
) -> Vec<StreamPart> {
    let mut next = streaming.to_vec();
    if let Some(part) = next.iter_mut().find(|part| part.id == id) {
        match kind {
            DeltaKind::Text => part.text.push_str(delta),
            DeltaKind::Reasoning => part.reasoning.push_str(delta),
        }
        return next;
    }
    let (text, reasoning) = match kind {
        DeltaKind::Text => (delta.to_string(), String::new()),
        DeltaKind::Reasoning => (String::new(), delta.to_string()),
    };
    next.push(StreamPart {
        id: id.to_string(),
        text,
        reasoning,
    });
    next
}

fn reload_event_type(kind: &str) -> bool {
    matches!(
        kind,
        "session.idle"
            | "session.execution.succeeded"
            | "session.execution.interrupted"
            | "session.execution.failed"
    )
}

/// ¿El evento pide recargar mensajes para esta sesión? (mismo filtro que
/// `apply_chat_event`).
pub fn event_requests_reload(event: &ChatEvent, session_id: Option<&str>) -> bool {
    if !reload_event_type(&event.kind) {
        return false;
    }
    let Some(session_id) = session_id.filter(|id| !id.is_empty()) else {
        return false;
    };
    let data = event.data.as_object();
    data.and_then(|data| data.get("sessionID"))
        .and_then(Value::as_str)
        .is_some_and(|event_session| event_session == session_id)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatEventResult {
    pub state: ChatStreamState,
    pub reload: bool,
}

fn unchanged(state: &ChatStreamState) -> ChatEventResult {
    ChatEventResult {
        state: state.clone(),
        reload: false,
    }
}

fn data_object(event: &ChatEvent) -> Option<&Map<String, Value>> {
    event.data.as_object()
}

fn non_empty_str<'a>(data: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a str> {
    data.and_then(|data| data.get(key))
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
}

pub fn apply_chat_event(
    state: &ChatStreamState,
    event: &ChatEvent,
    session_id: Option<&str>,
) -> ChatEventResult {
    let data = data_object(event);

    // La rama git se actualiza aunque no haya sesión activa o sea de otra sesión.
    if event.kind == "vcs.branch.updated" {
        if let Some(branch) = data
            .and_then(|data| data.get("branch"))
            .and_then(Value::as_str)
        {
            let mut next = state.clone();
            next.branch = Some(branch.to_string());
            return ChatEventResult {
                state: next,
                reload: false,
            };
        }
        return unchanged(state);
    }

    let Some(session_id) = session_id.filter(|id| !id.is_empty()) else {
        return unchanged(state);
    };
    let event_session = data
        .and_then(|data| data.get("sessionID"))
        .and_then(Value::as_str);
    if event_session != Some(session_id) {
        return unchanged(state);
    }

    match event.kind.as_str() {
        "session.text.started" => {
            let id = data
                .and_then(|data| data.get("assistantMessageID"))
                .and_then(Value::as_str)
                .unwrap_or("stream");
            if state.streaming.iter().any(|part| part.id == id) {
                return unchanged(state);
            }
            let mut next = state.clone();
            next.streaming.push(StreamPart {
                id: id.to_string(),
                text: String::new(),
                reasoning: String::new(),
            });
            ChatEventResult {
                state: next,
                reload: false,
            }
        }
        "session.model.selected" => {
            let Some(model) = data
                .and_then(|data| data.get("model"))
                .and_then(Value::as_object)
            else {
                return unchanged(state);
            };
            let (Some(provider_id), Some(id)) = (
                model.get("providerID").and_then(Value::as_str),
                model.get("id").and_then(Value::as_str),
            ) else {
                return unchanged(state);
            };
            let key = model_key(provider_id, id);
            let variant_value = model.get("variant");
            let variant = variant_value.and_then(Value::as_str).unwrap_or("");
            let applied_variant = match variant_value {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(value)) => value.clone(),
                Some(Value::Number(value)) => value.to_string(),
                Some(Value::Bool(value)) => value.to_string(),
                Some(_) => String::new(),
            };
            let mut next = state.clone();
            next.model_choice = key.clone();
            next.variant = variant.to_string();
            next.applied_model = format!("{session_id}|{key}|{applied_variant}");
            ChatEventResult {
                state: next,
                reload: false,
            }
        }
        "session.agent.selected" => {
            let Some(agent) = data
                .and_then(|data| data.get("agent"))
                .and_then(Value::as_str)
            else {
                return unchanged(state);
            };
            let mut next = state.clone();
            next.agent_choice = agent.to_string();
            next.applied_agent = format!("{session_id}|{agent}");
            ChatEventResult {
                state: next,
                reload: false,
            }
        }
        "session.text.delta" | "session.reasoning.delta" => {
            let id = data
                .and_then(|data| data.get("assistantMessageID"))
                .and_then(Value::as_str)
                .unwrap_or("stream");
            let delta = data
                .and_then(|data| data.get("delta"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let kind = if event.kind == "session.text.delta" {
                DeltaKind::Text
            } else {
                DeltaKind::Reasoning
            };
            let mut next = state.clone();
            next.streaming = append_delta(&state.streaming, id, delta, kind);
            ChatEventResult {
                state: next,
                reload: false,
            }
        }
        "session.tool.input.started" => {
            let Some(id) = non_empty_str(data, "id") else {
                return unchanged(state);
            };
            if data.and_then(|data| data.get("name")).and_then(Value::as_str) != Some("todowrite") {
                return unchanged(state);
            }
            if state.todo_tool_names.get(id).map(String::as_str) == Some("todowrite") {
                return unchanged(state);
            }
            let mut next = state.clone();
            next.todo_tool_names
                .insert(id.to_string(), "todowrite".to_string());
            ChatEventResult {
                state: next,
                reload: false,
            }
        }
        "session.tool.called" => {
            let id = non_empty_str(data, "id");
            let todos = if let Some(id) = id
                && state.todo_tool_names.get(id).map(String::as_str) == Some("todowrite")
            {
                to_agent_todos(data.and_then(|data| data.get("input")))
            } else {
                None
            };
            let mut next = state.clone();
            next.live_tools += 1;
            if let (Some(id), Some(todos)) = (id, todos) {
                next.pending_todos.insert(id.to_string(), todos);
            }
            ChatEventResult {
                state: next,
                reload: false,
            }
        }
        "session.tool.success" => {
            let Some(id) = non_empty_str(data, "id") else {
                return unchanged(state);
            };
            if !state.todo_tool_names.contains_key(id) && !state.pending_todos.contains_key(id) {
                return unchanged(state);
            }
            let pending = state.pending_todos.get(id).cloned();
            let mut next = state.clone();
            next.pending_todos.remove(id);
            next.todo_tool_names.remove(id);
            if let Some(todos) = pending {
                next.todos = Some(todos);
            }
            ChatEventResult {
                state: next,
                reload: false,
            }
        }
        "session.tool.failed" => {
            let Some(id) = non_empty_str(data, "id") else {
                return unchanged(state);
            };
            if !state.todo_tool_names.contains_key(id) && !state.pending_todos.contains_key(id) {
                return unchanged(state);
            }
            let mut next = state.clone();
            next.pending_todos.remove(id);
            next.todo_tool_names.remove(id);
            ChatEventResult {
                state: next,
                reload: false,
            }
        }
        "session.execution.started" => {
            let mut next = state.clone();
            next.busy = true;
            next.live_tools = 0;
            next.todo_tool_names.clear();
            next.pending_todos.clear();
            ChatEventResult {
                state: next,
                reload: false,
            }
        }
        "session.idle"
        | "session.execution.succeeded"
        | "session.execution.interrupted" => {
            let mut next = state.clone();
            next.busy = false;
            next.live_tools = 0;
            next.todo_tool_names.clear();
            next.pending_todos.clear();
            ChatEventResult {
                state: next,
                reload: true,
            }
        }
        "session.execution.failed" => {
            let error = data
                .and_then(|data| data.get("error"))
                .and_then(Value::as_object);
            let message = error
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .or_else(|| {
                    error
                        .and_then(|error| error.get("name"))
                        .and_then(Value::as_str)
                })
                .unwrap_or("La ejecución falló")
                .to_string();
            let mut next = state.clone();
            next.busy = false;
            next.live_tools = 0;
            next.error = Some(message);
            next.todo_tool_names.clear();
            next.pending_todos.clear();
            ChatEventResult {
                state: next,
                reload: true,
            }
        }
        _ => unchanged(state),
    }
}

/// Acciones de UI que también mutan el estado del stream (además de los eventos).
#[derive(Debug, Clone, PartialEq)]
pub enum ChatStreamAction {
    Event {
        event: Box<ChatEvent>,
        session_id: Option<String>,
    },
    Reset,
    WorkspaceChanged {
        model_choice: String,
        agent_choice: String,
        variant: String,
    },
    ModelChosen {
        key: String,
        model: Option<Box<ModelOption>>,
    },
    Choices {
        model_choice: Option<String>,
        agent_choice: Option<String>,
        variant: Option<String>,
    },
    CatalogResolved {
        models: Vec<ModelOption>,
        agents: Vec<AgentOption>,
        saved_model: Option<String>,
        saved_agent: Option<String>,
        workspace_model: Option<String>,
        server_default: Option<ModelRef>,
    },
    ExecutionStarted,
    ExecutionStopped,
    Busy(bool),
    StreamCleared,
    Error(Option<String>),
    Branch(Option<String>),
    Applied {
        model: Option<String>,
        agent: Option<String>,
    },
}

fn reset_state(state: &ChatStreamState) -> ChatStreamState {
    let mut next = state.clone();
    next.streaming.clear();
    next.busy = false;
    next.live_tools = 0;
    next.error = None;
    next.applied_model.clear();
    next.applied_agent.clear();
    next.todos = None;
    next.todo_tool_names.clear();
    next.pending_todos.clear();
    next
}

pub fn chat_stream_reducer(state: &ChatStreamState, action: ChatStreamAction) -> ChatStreamState {
    match action {
        ChatStreamAction::Event { event, session_id } => {
            apply_chat_event(state, &event, session_id.as_deref()).state
        }
        ChatStreamAction::Reset => reset_state(state),
        ChatStreamAction::WorkspaceChanged {
            model_choice,
            agent_choice,
            variant,
        } => {
            let mut next = reset_state(state);
            next.model_choice = model_choice;
            next.agent_choice = agent_choice;
            next.variant = variant;
            next
        }
        ChatStreamAction::ModelChosen { key, model } => {
            let mut next = state.clone();
            next.model_choice = key;
            next.variant = effective_variant(&state.variant, model.as_deref());
            next
        }
        ChatStreamAction::Choices {
            model_choice,
            agent_choice,
            variant,
        } => {
            let mut next = state.clone();
            if let Some(model_choice) = model_choice {
                next.model_choice = model_choice;
            }
            if let Some(agent_choice) = agent_choice {
                next.agent_choice = agent_choice;
            }
            if let Some(variant) = variant {
                next.variant = variant;
            }
            next
        }
        ChatStreamAction::CatalogResolved {
            models,
            agents,
            saved_model,
            saved_agent,
            workspace_model,
            server_default,
        } => {
            let mut next = state.clone();
            next.model_choice = resolve_model_choice(&super::selection::ModelChoiceInput {
                current: &state.model_choice,
                saved: saved_model.as_deref(),
                workspace_model: workspace_model.as_deref(),
                server_default: server_default.as_ref(),
                options: &models,
            });
            next.agent_choice = resolve_agent_choice(&super::selection::AgentChoiceInput {
                current: &state.agent_choice,
                saved: saved_agent.as_deref(),
                options: &agents,
            });
            next
        }
        ChatStreamAction::ExecutionStarted => {
            let mut next = state.clone();
            next.busy = true;
            next.live_tools = 0;
            next
        }
        ChatStreamAction::ExecutionStopped => {
            let mut next = state.clone();
            next.busy = false;
            next.live_tools = 0;
            next
        }
        ChatStreamAction::Busy(busy) => {
            if state.busy == busy {
                return state.clone();
            }
            let mut next = state.clone();
            next.busy = busy;
            next
        }
        ChatStreamAction::StreamCleared => {
            if state.streaming.is_empty() {
                return state.clone();
            }
            let mut next = state.clone();
            next.streaming.clear();
            next
        }
        ChatStreamAction::Error(error) => {
            if state.error == error {
                return state.clone();
            }
            let mut next = state.clone();
            next.error = error;
            next
        }
        ChatStreamAction::Branch(branch) => {
            if state.branch == branch {
                return state.clone();
            }
            let mut next = state.clone();
            next.branch = branch;
            next
        }
        ChatStreamAction::Applied { model, agent } => {
            let mut next = state.clone();
            if let Some(model) = model {
                next.applied_model = model;
            }
            if let Some(agent) = agent {
                next.applied_agent = agent;
            }
            next
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::chat::agent_todos::TodoStatus;
    use serde_json::json;

    const SESSION: &str = "s1";

    fn base() -> ChatStreamState {
        initial_chat_stream_state(ChatStreamInit {
            branch: Some("main".into()),
            ..Default::default()
        })
    }

    fn apply_event(
        current: &ChatStreamState,
        kind: &str,
        data: Option<Value>,
        session_id: Option<&str>,
    ) -> ChatEventResult {
        apply_chat_event(
            current,
            &ChatEvent {
                kind: kind.into(),
                data: data.unwrap_or(Value::Null),
            },
            session_id,
        )
    }

    fn apply(
        current: &ChatStreamState,
        kind: &str,
        data: Option<Value>,
    ) -> ChatEventResult {
        apply_event(current, kind, data, Some(SESSION))
    }

    fn todo(content: &str, status: TodoStatus) -> AgentTodo {
        AgentTodo {
            content: content.into(),
            status,
        }
    }

    #[test]
    fn filtra_eventos_de_otra_sesion_o_sin_sesion() {
        let current = base();
        for session_id in [None, Some("otra")] {
            let result = apply_event(
                &current,
                "session.text.delta",
                Some(json!({ "sessionID": SESSION, "delta": "x" })),
                session_id,
            );
            assert_eq!(result.state, current);
            assert!(!result.reload);
        }
        let mismatch = apply(
            &current,
            "session.execution.started",
            Some(json!({ "sessionID": "otra" })),
        );
        assert_eq!(mismatch.state, current);
    }

    #[test]
    fn tipo_desconocido_no_cambia_nada() {
        let current = base();
        let result = apply(&current, "session.algo", Some(json!({ "sessionID": SESSION })));
        assert_eq!(result.state, current);
        assert!(!result.reload);
    }

    #[test]
    fn actualiza_la_rama_incluso_sin_sesion_o_de_otra_sesion() {
        let result = apply_event(
            &base(),
            "vcs.branch.updated",
            Some(json!({ "branch": "feature" })),
            None,
        );
        assert_eq!(result.state.branch.as_deref(), Some("feature"));
        assert!(!result.reload);

        let result = apply_event(
            &base(),
            "vcs.branch.updated",
            Some(json!({ "branch": "feature", "sessionID": "otra" })),
            Some(SESSION),
        );
        assert_eq!(result.state.branch.as_deref(), Some("feature"));
    }

    #[test]
    fn branch_no_string_se_ignora() {
        let current = base();
        assert_eq!(
            apply(&current, "vcs.branch.updated", Some(json!({ "branch": 42 }))).state,
            current
        );
        assert_eq!(
            apply(&current, "vcs.branch.updated", Some(json!({}))).state,
            current
        );
    }

    #[test]
    fn text_started_crea_el_part_y_repetido_no_duplica() {
        let first = apply(
            &base(),
            "session.text.started",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1" })),
        );
        assert_eq!(
            first.state.streaming,
            vec![StreamPart {
                id: "m1".into(),
                text: String::new(),
                reasoning: String::new(),
            }]
        );
        let again = apply(
            &first.state,
            "session.text.started",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1" })),
        );
        assert_eq!(again.state.streaming.len(), 1);
    }

    #[test]
    fn sin_assistant_message_id_usa_stream() {
        let result = apply(
            &base(),
            "session.text.started",
            Some(json!({ "sessionID": SESSION })),
        );
        assert_eq!(result.state.streaming[0].id, "stream");
    }

    #[test]
    fn text_delta_acumula_y_crea_el_part_si_no_existe() {
        let mut current = base();
        current = apply(
            &current,
            "session.text.delta",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1", "delta": "ho" })),
        )
        .state;
        current = apply(
            &current,
            "session.text.delta",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1", "delta": "la" })),
        )
        .state;
        assert_eq!(
            current.streaming,
            vec![StreamPart {
                id: "m1".into(),
                text: "hola".into(),
                reasoning: String::new(),
            }]
        );
    }

    #[test]
    fn reasoning_delta_acumula_en_reasoning() {
        let mut current = apply(
            &base(),
            "session.text.started",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1" })),
        )
        .state;
        current = apply(
            &current,
            "session.reasoning.delta",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1", "delta": "pens" })),
        )
        .state;
        current = apply(
            &current,
            "session.reasoning.delta",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1", "delta": "ando" })),
        )
        .state;
        assert_eq!(
            current.streaming,
            vec![StreamPart {
                id: "m1".into(),
                text: String::new(),
                reasoning: "pensando".into(),
            }]
        );
    }

    #[test]
    fn parts_independientes_conviven() {
        let mut current = base();
        current = apply(
            &current,
            "session.text.delta",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1", "delta": "a" })),
        )
        .state;
        current = apply(
            &current,
            "session.text.delta",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m2", "delta": "b" })),
        )
        .state;
        assert_eq!(
            current.streaming,
            vec![
                StreamPart { id: "m1".into(), text: "a".into(), reasoning: String::new() },
                StreamPart { id: "m2".into(), text: "b".into(), reasoning: String::new() },
            ]
        );
    }

    #[test]
    fn delta_ausente_se_trata_como_vacio() {
        let result = apply(
            &base(),
            "session.text.delta",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1" })),
        );
        assert_eq!(
            result.state.streaming,
            vec![StreamPart {
                id: "m1".into(),
                text: String::new(),
                reasoning: String::new(),
            }]
        );
    }

    #[test]
    fn model_selected_actualiza_choice_variant_y_firma() {
        let result = apply(
            &base(),
            "session.model.selected",
            Some(json!({
                "sessionID": SESSION,
                "model": { "providerID": "anthropic", "id": "claude", "variant": "high" }
            })),
        );
        assert_eq!(result.state.model_choice, "anthropic/claude");
        assert_eq!(result.state.variant, "high");
        assert_eq!(result.state.applied_model, "s1|anthropic/claude|high");
    }

    #[test]
    fn model_selected_sin_variant_deja_variant_vacio_y_firma_con_el_vacio() {
        let result = apply(
            &base(),
            "session.model.selected",
            Some(json!({
                "sessionID": SESSION,
                "model": { "providerID": "openai", "id": "gpt" }
            })),
        );
        assert_eq!(result.state.variant, "");
        assert_eq!(result.state.applied_model, "s1|openai/gpt|");
    }

    #[test]
    fn model_invalido_se_ignora() {
        let current = base();
        assert_eq!(
            apply(
                &current,
                "session.model.selected",
                Some(json!({ "sessionID": SESSION, "model": { "providerID": "x" } }))
            )
            .state,
            current
        );
        assert_eq!(
            apply(
                &current,
                "session.model.selected",
                Some(json!({ "sessionID": SESSION, "model": null }))
            )
            .state,
            current
        );
        assert_eq!(
            apply(
                &current,
                "session.model.selected",
                Some(json!({ "sessionID": SESSION }))
            )
            .state,
            current
        );
    }

    #[test]
    fn agent_selected_string_actualiza_choice_y_firma() {
        let result = apply(
            &base(),
            "session.agent.selected",
            Some(json!({ "sessionID": SESSION, "agent": "plan" })),
        );
        assert_eq!(result.state.agent_choice, "plan");
        assert_eq!(result.state.applied_agent, "s1|plan");
    }

    #[test]
    fn agent_no_string_se_ignora() {
        let current = base();
        assert_eq!(
            apply(
                &current,
                "session.agent.selected",
                Some(json!({ "sessionID": SESSION, "agent": 7 }))
            )
            .state,
            current
        );
    }

    #[test]
    fn tool_called_incrementa_live_tools() {
        let mut current = base();
        current = apply(
            &current,
            "session.tool.called",
            Some(json!({ "sessionID": SESSION })),
        )
        .state;
        current = apply(
            &current,
            "session.tool.called",
            Some(json!({ "sessionID": SESSION })),
        )
        .state;
        assert_eq!(current.live_tools, 2);
    }

    #[test]
    fn execution_started_pone_busy_y_resetea_live_tools() {
        let mut current = base();
        current.live_tools = 3;
        let result = apply(
            &current,
            "session.execution.started",
            Some(json!({ "sessionID": SESSION })),
        );
        assert!(result.state.busy);
        assert_eq!(result.state.live_tools, 0);
        assert!(!result.reload);
    }

    #[test]
    fn eventos_terminales_terminan_la_ejecucion_y_piden_reload() {
        for kind in [
            "session.idle",
            "session.execution.succeeded",
            "session.execution.interrupted",
        ] {
            let mut current = base();
            current.busy = true;
            current.live_tools = 2;
            let result = apply(&current, kind, Some(json!({ "sessionID": SESSION })));
            assert!(!result.state.busy);
            assert_eq!(result.state.live_tools, 0);
            assert!(result.reload);
        }
    }

    #[test]
    fn execution_failed_usa_message_luego_name_luego_default() {
        let with_message = apply(
            &base(),
            "session.execution.failed",
            Some(json!({
                "sessionID": SESSION,
                "error": { "message": "boom", "name": "E" }
            })),
        );
        assert_eq!(with_message.state.error.as_deref(), Some("boom"));
        assert!(!with_message.state.busy);
        assert!(with_message.reload);

        let with_name = apply(
            &base(),
            "session.execution.failed",
            Some(json!({ "sessionID": SESSION, "error": { "name": "RateLimit" } })),
        );
        assert_eq!(with_name.state.error.as_deref(), Some("RateLimit"));

        let bare = apply(
            &base(),
            "session.execution.failed",
            Some(json!({ "sessionID": SESSION })),
        );
        assert_eq!(bare.state.error.as_deref(), Some("La ejecución falló"));
    }

    #[test]
    fn eventos_sin_data_se_tratan_como_objeto_vacio() {
        let current = base();
        let result = apply_event(
            &current,
            "session.execution.started",
            None,
            Some(SESSION),
        );
        assert_eq!(result.state, current);
        let branch = apply_event(&current, "vcs.branch.updated", None, Some(SESSION));
        assert_eq!(branch.state, current);
    }

    fn started(current: &ChatStreamState, name: &str, id: &str) -> ChatStreamState {
        apply(
            current,
            "session.tool.input.started",
            Some(json!({ "sessionID": SESSION, "id": id, "name": name })),
        )
        .state
    }

    fn called(current: &ChatStreamState, todo_input: Value, id: &str) -> ChatStreamState {
        apply(
            current,
            "session.tool.called",
            Some(json!({ "sessionID": SESSION, "id": id, "input": todo_input })),
        )
        .state
    }

    #[test]
    fn publica_la_lista_al_confirmar_el_success_no_antes() {
        let todos = vec![
            todo("Leer", TodoStatus::Completed),
            todo("Escribir", TodoStatus::InProgress),
        ];
        let mut current = started(&base(), "todowrite", "tool-1");
        current = called(&current, json!({ "todos": [
            { "content": "Leer", "status": "completed" },
            { "content": "Escribir", "status": "in_progress" }
        ] }), "tool-1");
        assert_eq!(current.todos, None);
        assert_eq!(current.pending_todos.get("tool-1"), Some(&todos));

        current = apply(
            &current,
            "session.tool.success",
            Some(json!({ "sessionID": SESSION, "id": "tool-1" })),
        )
        .state;
        assert_eq!(current.todos, Some(todos));
        assert!(current.pending_todos.is_empty());
        assert!(current.todo_tool_names.is_empty());
    }

    #[test]
    fn failed_descarta_la_lista_pendiente_sin_publicar() {
        let mut current = started(&base(), "todowrite", "tool-1");
        current = called(&current, json!({ "todos": [{ "content": "Leer", "status": "pending" }] }), "tool-1");
        current = apply(
            &current,
            "session.tool.failed",
            Some(json!({ "sessionID": SESSION, "id": "tool-1" })),
        )
        .state;
        assert_eq!(current.todos, None);
        assert!(current.pending_todos.is_empty());
        assert!(current.todo_tool_names.is_empty());
    }

    #[test]
    fn lista_vacia_confirmada_limpia_los_todos() {
        let mut current = base();
        current.todos = Some(vec![todo("Leer", TodoStatus::Completed)]);
        current = started(&current, "todowrite", "tool-1");
        current = called(&current, json!({ "todos": [] }), "tool-1");
        current = apply(
            &current,
            "session.tool.success",
            Some(json!({ "sessionID": SESSION, "id": "tool-1" })),
        )
        .state;
        assert_eq!(current.todos, Some(vec![]));
    }

    #[test]
    fn otras_herramientas_no_se_interpretan_como_todowrite() {
        let todos = json!({ "todos": [{ "content": "Leer", "status": "pending" }] });
        let mut current = started(&base(), "bash", "tool-1");
        current = called(&current, todos, "tool-1");
        assert!(current.pending_todos.is_empty());
        current = apply(
            &current,
            "session.tool.success",
            Some(json!({ "sessionID": SESSION, "id": "tool-1" })),
        )
        .state;
        assert_eq!(current.todos, None);
    }

    #[test]
    fn sin_input_started_no_hay_forma_fiable_de_saber_el_nombre() {
        let mut current = called(&base(), json!({ "todos": [] }), "tool-1");
        assert!(current.pending_todos.is_empty());
        current = apply(
            &current,
            "session.tool.success",
            Some(json!({ "sessionID": SESSION, "id": "tool-1" })),
        )
        .state;
        assert_eq!(current.todos, None);
    }

    #[test]
    fn reset_limpia_todos_y_correlaciones() {
        let todos = vec![todo("Leer", TodoStatus::Completed)];
        let mut with_state = base();
        with_state.todos = Some(todos.clone());
        with_state.pending_todos.insert("tool-1".into(), todos.clone());
        with_state.todo_tool_names.insert("tool-1".into(), "todowrite".into());
        let reset = chat_stream_reducer(&with_state, ChatStreamAction::Reset);
        assert_eq!(reset.todos, None);
        assert!(reset.pending_todos.is_empty());
        assert!(reset.todo_tool_names.is_empty());
    }

    #[test]
    fn no_muta_el_estado_anterior() {
        let mut current = base();
        current.streaming.push(StreamPart {
            id: "m1".into(),
            text: "a".into(),
            reasoning: String::new(),
        });
        let frozen = current.clone();
        let _ = apply(
            &current,
            "session.text.delta",
            Some(json!({ "sessionID": SESSION, "assistantMessageID": "m1", "delta": "b" })),
        );
        let _ = apply(
            &current,
            "session.execution.started",
            Some(json!({ "sessionID": SESSION })),
        );
        assert_eq!(current, frozen);
    }

    #[test]
    fn event_requests_reload_solo_eventos_terminales_de_la_sesion_activa() {
        let idle = ChatEvent::with_data("session.idle", json!({ "sessionID": "s1" }));
        assert!(event_requests_reload(&idle, Some("s1")));
        assert!(!event_requests_reload(&idle, Some("s2")));
        assert!(!event_requests_reload(&idle, None));
        assert!(!event_requests_reload(&idle, Some("")));
        let delta = ChatEvent::with_data("session.text.delta", json!({ "sessionID": "s1" }));
        assert!(!event_requests_reload(&delta, Some("s1")));
        let failed =
            ChatEvent::with_data("session.execution.failed", json!({ "sessionID": "s1" }));
        assert!(event_requests_reload(&failed, Some("s1")));
    }

    fn action_state() -> ChatStreamState {
        initial_chat_stream_state(ChatStreamInit {
            branch: None,
            model_choice: "a/b".into(),
            agent_choice: "build".into(),
            variant: String::new(),
        })
    }

    fn claude() -> ModelOption {
        ModelOption {
            key: "anthropic/claude".into(),
            provider_id: "anthropic".into(),
            id: "claude".into(),
            name: "Claude".into(),
            variants: vec!["high".into()],
            details: None,
        }
    }

    #[test]
    fn reset_limpia_streaming_busy_error_y_firmas_sin_tocar_choices_ni_rama() {
        let mut current = action_state();
        current.streaming.push(StreamPart {
            id: "m1".into(),
            text: "x".into(),
            reasoning: String::new(),
        });
        current.busy = true;
        current.live_tools = 3;
        current.error = Some("fallo".into());
        current.applied_model = "s1|a/b|".into();
        current.applied_agent = "s1|build".into();
        current.branch = Some("main".into());
        let next = chat_stream_reducer(&current, ChatStreamAction::Reset);
        assert!(next.streaming.is_empty());
        assert!(!next.busy);
        assert_eq!(next.live_tools, 0);
        assert_eq!(next.error, None);
        assert_eq!(next.applied_model, "");
        assert_eq!(next.applied_agent, "");
        assert_eq!(next.model_choice, "a/b");
        assert_eq!(next.branch.as_deref(), Some("main"));
    }

    #[test]
    fn workspace_changed_resetea_y_recarga_las_choices_guardadas() {
        let mut current = action_state();
        current.busy = true;
        current.applied_model = "x".into();
        let next = chat_stream_reducer(
            &current,
            ChatStreamAction::WorkspaceChanged {
                model_choice: "openai/gpt".into(),
                agent_choice: "plan".into(),
                variant: "high".into(),
            },
        );
        assert_eq!(next.model_choice, "openai/gpt");
        assert_eq!(next.agent_choice, "plan");
        assert_eq!(next.variant, "high");
        assert!(!next.busy);
        assert_eq!(next.applied_model, "");
    }

    #[test]
    fn model_chosen_conserva_la_variante_solo_si_el_nuevo_modelo_la_soporta() {
        let mut current = action_state();
        current.variant = "high".into();
        let supported = chat_stream_reducer(
            &current,
            ChatStreamAction::ModelChosen {
                key: claude().key,
                model: Some(Box::new(claude())),
            },
        );
        assert_eq!(supported.variant, "high");
        let gpt = ModelOption {
            key: "openai/gpt".into(),
            id: "gpt".into(),
            variants: Vec::new(),
            ..claude()
        };
        let unsupported = chat_stream_reducer(
            &current,
            ChatStreamAction::ModelChosen {
                key: gpt.key.clone(),
                model: Some(Box::new(gpt)),
            },
        );
        assert_eq!(unsupported.variant, "");
        let unknown = chat_stream_reducer(
            &current,
            ChatStreamAction::ModelChosen {
                key: "x/y".into(),
                model: None,
            },
        );
        assert_eq!(unknown.model_choice, "x/y");
    }

    #[test]
    fn choices_actualiza_solo_los_campos_presentes() {
        let current = action_state();
        let next = chat_stream_reducer(
            &current,
            ChatStreamAction::Choices {
                model_choice: None,
                agent_choice: Some("plan".into()),
                variant: None,
            },
        );
        assert_eq!(next.agent_choice, "plan");
        assert_eq!(next.model_choice, current.model_choice);
    }

    #[test]
    fn catalog_resolved_aplica_la_prioridad_con_el_estado_actual() {
        let mut current = action_state();
        current.model_choice.clear();
        current.agent_choice.clear();
        let next = chat_stream_reducer(
            &current,
            ChatStreamAction::CatalogResolved {
                models: vec![claude()],
                agents: vec![AgentOption {
                    id: "build".into(),
                    name: "Build".into(),
                }],
                saved_model: None,
                saved_agent: None,
                workspace_model: Some("anthropic/claude".into()),
                server_default: None,
            },
        );
        assert_eq!(next.model_choice, "anthropic/claude");
        assert_eq!(next.agent_choice, "build");
    }

    #[test]
    fn acciones_simples_de_ui() {
        let mut current = action_state();
        current.live_tools = 2;
        current = chat_stream_reducer(&current, ChatStreamAction::ExecutionStarted);
        assert!(current.busy);
        assert_eq!(current.live_tools, 0);

        current = chat_stream_reducer(
            &current,
            ChatStreamAction::Event {
                event: Box::new(ChatEvent::with_data(
                    "session.text.delta",
                    json!({ "sessionID": "s1", "assistantMessageID": "m", "delta": "t" }),
                )),
                session_id: Some("s1".into()),
            },
        );
        assert_eq!(current.streaming.len(), 1);
        current = chat_stream_reducer(&current, ChatStreamAction::StreamCleared);
        assert!(current.streaming.is_empty());

        current = chat_stream_reducer(&current, ChatStreamAction::ExecutionStopped);
        assert!(!current.busy);

        current = chat_stream_reducer(&current, ChatStreamAction::Busy(true));
        assert!(current.busy);
        assert_eq!(current.live_tools, 0);

        current = chat_stream_reducer(&current, ChatStreamAction::Error(Some("boom".into())));
        assert_eq!(current.error.as_deref(), Some("boom"));
        current = chat_stream_reducer(&current, ChatStreamAction::Error(None));
        assert_eq!(current.error, None);

        current = chat_stream_reducer(&current, ChatStreamAction::Branch(Some("dev".into())));
        assert_eq!(current.branch.as_deref(), Some("dev"));

        current = chat_stream_reducer(
            &current,
            ChatStreamAction::Applied {
                model: Some("s1|a/b|".into()),
                agent: Some("s1|build".into()),
            },
        );
        assert_eq!(current.applied_model, "s1|a/b|");
        assert_eq!(current.applied_agent, "s1|build");
    }

    #[test]
    fn event_delega_en_apply_chat_event() {
        let current = action_state();
        let next = chat_stream_reducer(
            &current,
            ChatStreamAction::Event {
                event: Box::new(ChatEvent::with_data(
                    "session.tool.called",
                    json!({ "sessionID": "s1" }),
                )),
                session_id: Some("s1".into()),
            },
        );
        assert_eq!(next.live_tools, 1);
    }
}
