//! Mapeo de mensajes del servidor opencode al modelo de chat de la UI,
//! portado de `OpenConfApp/src/domain/chat/messages.ts`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::agent_todos::{AgentTodo, to_agent_todos};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolStatus {
    Running,
    Completed,
    Error,
}

/// Llamada que hizo un script de Code Mode (`execute`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallActivity {
    pub id: String,
    pub name: String,
    pub status: ToolStatus,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolActivity {
    pub id: String,
    pub name: String,
    pub status: ToolStatus,
    pub detail: String,
    /// Solo en `todowrite` completado: `Some(None)` es lista inválida (`null`),
    /// `None` es campo ausente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub todos: Option<Option<Vec<AgentTodo>>>,
    /// Solo en `execute`: JavaScript que escribió el modelo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Solo en `execute`: retorno que leyó el modelo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// Solo en `execute`: llamadas que hizo el script, en orden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls: Option<Vec<ToolCallActivity>>,
    /// Solo en `execute`: el motor recortó el resultado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageModel {
    #[serde(rename = "providerID")]
    pub provider_id: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub role: ChatRole,
    pub text: String,
    pub reasoning: String,
    pub tools: Vec<ToolActivity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<MessageModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub created: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawToolContent {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawToolCall {
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub input: Option<Map<String, Value>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawToolMetadata {
    #[serde(default)]
    pub tool_calls: Option<Vec<RawToolCall>>,
    #[serde(default)]
    pub truncated: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawToolState {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub input: Option<Map<String, Value>>,
    #[serde(default)]
    pub content: Option<Vec<RawToolContent>>,
    #[serde(default)]
    pub metadata: Option<RawToolMetadata>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawPart {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub state: Option<RawToolState>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawModel {
    #[serde(rename = "providerID")]
    pub provider_id: String,
    pub id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawTime {
    #[serde(default)]
    pub created: Option<i64>,
    #[serde(default)]
    pub completed: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawMessage {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub content: Option<Vec<RawPart>>,
    #[serde(default)]
    pub model: Option<RawModel>,
    #[serde(default)]
    pub agent: Option<Value>,
    #[serde(default)]
    pub time: Option<RawTime>,
}

/// Mensaje crudo del servidor con los campos de consumo que lee el inspector.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RawSessionMessage {
    #[serde(flatten)]
    pub message: RawMessage,
    #[serde(default)]
    pub cost: Option<f64>,
    #[serde(default)]
    pub tokens: Option<RawSessionTokens>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawSessionTokens {
    pub input: u64,
    pub output: u64,
    pub cache: RawSessionCacheTokens,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawSessionCacheTokens {
    pub read: u64,
    pub write: u64,
}

fn detail_from_input(input: Option<&Map<String, Value>>) -> String {
    let Some(input) = input else {
        return String::new();
    };
    let keys = [
        "command",
        "description",
        "filePath",
        "path",
        "pattern",
        "query",
        "url",
    ];
    let mut candidate = None;
    for key in keys {
        if let Some(value) = input.get(key)
            && !value.is_null()
        {
            candidate = Some(value);
            break;
        }
    }
    let Some(Value::String(candidate)) = candidate else {
        return String::new();
    };
    candidate
        .split('\n')
        .next()
        .unwrap_or("")
        .chars()
        .take(160)
        .collect()
}

pub fn tool_detail(state: Option<&RawToolState>) -> String {
    detail_from_input(state.and_then(|state| state.input.as_ref()))
}

pub fn tool_status(status: Option<&str>) -> ToolStatus {
    match status {
        Some("error") => ToolStatus::Error,
        Some("running" | "streaming") => ToolStatus::Running,
        _ => ToolStatus::Completed,
    }
}

fn execute_result(state: &RawToolState) -> String {
    let Some(content) = state.content.as_ref() else {
        return String::new();
    };
    content
        .iter()
        .filter(|part| part.kind.as_deref() == Some("text") && part.text.is_some())
        .map(|part| part.text.as_deref().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn execute_calls(state: &RawToolState) -> Option<Vec<ToolCallActivity>> {
    let calls = state.metadata.as_ref()?.tool_calls.as_ref()?;
    Some(
        calls
            .iter()
            .enumerate()
            .map(|(index, call)| {
                let name = call.tool.clone().unwrap_or_else(|| "tool".to_string());
                ToolCallActivity {
                    id: format!("{name}-{index}"),
                    status: tool_status(call.status.as_deref()),
                    detail: detail_from_input(call.input.as_ref()),
                    name,
                }
            })
            .collect(),
    )
}

pub fn to_tool_activity(part: &RawPart, index: usize) -> ToolActivity {
    let state = part.state.clone().unwrap_or_default();
    let status = tool_status(state.status.as_deref());
    let name = part.name.clone().unwrap_or_else(|| "tool".to_string());
    let id = part
        .id
        .clone()
        .unwrap_or_else(|| format!("{name}-{index}"));
    let todos = if name == "todowrite" && status == ToolStatus::Completed {
        let input_value = state.input.as_ref().map(|map| Value::Object(map.clone()));
        Some(to_agent_todos(input_value.as_ref()))
    } else {
        None
    };
    let activity = ToolActivity {
        id,
        name: name.clone(),
        status,
        detail: detail_from_input(state.input.as_ref()),
        todos,
        code: None,
        result: None,
        calls: None,
        truncated: None,
    };
    if name != "execute" {
        return activity;
    }

    let code = state
        .input
        .as_ref()
        .and_then(|input| input.get("code"))
        .and_then(Value::as_str)
        .filter(|code| !code.is_empty())
        .map(str::to_string);
    let result = execute_result(&state);
    let calls = execute_calls(&state).filter(|calls| !calls.is_empty());
    let truncated = state
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.truncated)
        .unwrap_or(false);
    ToolActivity {
        code,
        result: if result.is_empty() { None } else { Some(result) },
        calls,
        truncated: if truncated { Some(true) } else { None },
        ..activity
    }
}

fn by_created(a: &ChatMessage, b: &ChatMessage) -> std::cmp::Ordering {
    a.created.cmp(&b.created)
}

/// Sustituye el id local de un mensaje recién enviado por el id que devolvió el
/// servidor, para que la recarga incremental lo reconcilie sin duplicarlo.
pub fn replace_chat_message_id(
    messages: &[ChatMessage],
    from_id: &str,
    to_id: &str,
) -> Vec<ChatMessage> {
    if from_id == to_id {
        return messages.to_vec();
    }
    let Some(index) = messages.iter().position(|message| message.id == from_id) else {
        return messages.to_vec();
    };
    let mut next = messages.to_vec();
    next[index].id = to_id.to_string();
    next
}

/// Fusiona una página incremental con el historial visible. Sustituye por id
/// (el servidor puede reenviar un mensaje actualizado) y conserva las
/// referencias de los mensajes ya presentes.
pub fn merge_chat_messages(
    current: &[ChatMessage],
    incoming: &[ChatMessage],
) -> Vec<ChatMessage> {
    if incoming.is_empty() {
        return current.to_vec();
    }
    let mut by_id: Vec<ChatMessage> = current.to_vec();
    for message in incoming {
        if let Some(existing) = by_id.iter_mut().find(|item| item.id == message.id) {
            *existing = message.clone();
        } else {
            by_id.push(message.clone());
        }
    }
    by_id.sort_by(by_created);
    by_id
}

pub fn to_chat_messages(raw: &[RawMessage]) -> Vec<ChatMessage> {
    let mut messages = Vec::new();
    for item in raw {
        if item.kind.as_deref() == Some("user") {
            messages.push(ChatMessage {
                id: item.id.clone(),
                role: ChatRole::User,
                text: item.text.clone().unwrap_or_default(),
                reasoning: String::new(),
                tools: Vec::new(),
                model: None,
                agent: None,
                created: item.time.as_ref().and_then(|time| time.created).unwrap_or(0),
                completed: None,
            });
            continue;
        }
        if item.kind.as_deref() != Some("assistant") {
            continue;
        }

        let content = item.content.as_deref().unwrap_or(&[]);
        let text = content
            .iter()
            .filter(|part| part.kind.as_deref() == Some("text"))
            .map(|part| part.text.as_deref().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n\n")
            .trim()
            .to_string();
        let reasoning = content
            .iter()
            .filter(|part| part.kind.as_deref() == Some("reasoning"))
            .map(|part| part.text.as_deref().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n\n")
            .trim()
            .to_string();
        let tools = content
            .iter()
            .filter(|part| part.kind.as_deref() == Some("tool"))
            .enumerate()
            .map(|(index, part)| to_tool_activity(part, index))
            .collect::<Vec<_>>();

        if text.is_empty() && reasoning.is_empty() && tools.is_empty() {
            continue;
        }

        messages.push(ChatMessage {
            id: item.id.clone(),
            role: ChatRole::Assistant,
            text,
            reasoning,
            tools,
            model: item.model.as_ref().map(|model| MessageModel {
                provider_id: model.provider_id.clone(),
                id: model.id.clone(),
            }),
            agent: item
                .agent
                .as_ref()
                .and_then(Value::as_str)
                .map(str::to_string),
            created: item.time.as_ref().and_then(|time| time.created).unwrap_or(0),
            completed: item.time.as_ref().and_then(|time| time.completed),
        });
    }
    messages.sort_by(by_created);
    messages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::chat::agent_todos::TodoStatus;
    use serde_json::json;

    fn part(value: Value) -> RawPart {
        serde_json::from_value(value).unwrap()
    }

    fn raw(value: Value) -> RawMessage {
        serde_json::from_value(value).unwrap()
    }

    fn detail(value: Value) -> RawToolState {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn tool_detail_prioridad() {
        assert_eq!(
            tool_detail(Some(&detail(json!({ "input": { "command": "ls", "description": "d" } })))),
            "ls"
        );
        assert_eq!(
            tool_detail(Some(&detail(json!({ "input": { "description": "d", "filePath": "f" } })))),
            "d"
        );
        assert_eq!(
            tool_detail(Some(&detail(json!({ "input": { "filePath": "f", "path": "p" } })))),
            "f"
        );
        assert_eq!(
            tool_detail(Some(&detail(json!({ "input": { "path": "p", "pattern": "x" } })))),
            "p"
        );
        assert_eq!(
            tool_detail(Some(&detail(json!({ "input": { "pattern": "x", "query": "q" } })))),
            "x"
        );
        assert_eq!(
            tool_detail(Some(&detail(json!({ "input": { "query": "q", "url": "u" } })))),
            "q"
        );
        assert_eq!(
            tool_detail(Some(&detail(json!({ "input": { "url": "u" } })))),
            "u"
        );
    }

    #[test]
    fn tool_detail_solo_primera_linea_y_maximo_160() {
        assert_eq!(
            tool_detail(Some(&detail(
                json!({ "input": { "command": "echo hola\necho adios" } })
            ))),
            "echo hola"
        );
        let long = "a".repeat(200);
        assert_eq!(
            tool_detail(Some(&detail(json!({ "input": { "command": long } })))),
            "a".repeat(160)
        );
    }

    #[test]
    fn tool_detail_input_no_string_o_ausente_vacio() {
        assert_eq!(
            tool_detail(Some(&detail(json!({ "input": { "command": 42 } })))),
            ""
        );
        assert_eq!(tool_detail(Some(&detail(json!({ "input": {} })))), "");
        assert_eq!(tool_detail(Some(&detail(json!({})))), "");
        assert_eq!(tool_detail(None), "");
    }

    #[test]
    fn tool_detail_salta_valores_null_al_siguiente_candidato() {
        let state = detail(json!({ "input": { "command": null, "description": "d" } }));
        assert_eq!(tool_detail(Some(&state)), "d");
    }

    #[test]
    fn to_tool_activity_estados() {
        let status = |value: Value| to_tool_activity(&part(value), 0).status;
        assert_eq!(status(json!({ "state": { "status": "error" } })), ToolStatus::Error);
        assert_eq!(status(json!({ "state": { "status": "running" } })), ToolStatus::Running);
        assert_eq!(status(json!({ "state": { "status": "streaming" } })), ToolStatus::Running);
        assert_eq!(
            status(json!({ "state": { "status": "completed" } })),
            ToolStatus::Completed
        );
        assert_eq!(status(json!({ "state": {} })), ToolStatus::Completed);
        assert_eq!(status(json!({})), ToolStatus::Completed);
    }

    #[test]
    fn to_tool_activity_id_y_name_con_fallbacks() {
        let first = to_tool_activity(&part(json!({ "id": "t1", "name": "bash" })), 0);
        assert_eq!(first.id, "t1");
        assert_eq!(first.name, "bash");
        let second = to_tool_activity(&part(json!({ "name": "bash" })), 3);
        assert_eq!(second.id, "bash-3");
        assert_eq!(second.name, "bash");
        let third = to_tool_activity(&part(json!({})), 3);
        assert_eq!(third.id, "tool-3");
        assert_eq!(third.name, "tool");
    }

    #[test]
    fn to_tool_activity_detail_sale_del_input() {
        let activity = to_tool_activity(
            &part(json!({ "state": { "input": { "command": "pnpm test" } } })),
            0,
        );
        assert_eq!(activity.detail, "pnpm test");
    }

    #[test]
    fn to_tool_activity_execute_adjunta_codigo_resultado_y_llamadas() {
        let activity = to_tool_activity(
            &part(json!({
                "id": "call_1",
                "name": "execute",
                "state": {
                    "status": "completed",
                    "input": { "code": "const [a] = await Promise.all([...]); return a" },
                    "content": [{ "type": "text", "text": "{\"ok\":true}" }],
                    "metadata": {
                        "toolCalls": [
                            { "tool": "read", "status": "completed", "input": { "path": "README.md" } },
                            { "tool": "grep", "status": "error", "input": { "pattern": "TODO" } }
                        ],
                        "truncated": true
                    }
                }
            })),
            0,
        );
        assert!(activity.code.as_deref().unwrap().contains("Promise.all"));
        assert_eq!(activity.result.as_deref(), Some("{\"ok\":true}"));
        assert_eq!(activity.truncated, Some(true));
        assert_eq!(
            activity.calls,
            Some(vec![
                ToolCallActivity {
                    id: "read-0".into(),
                    name: "read".into(),
                    status: ToolStatus::Completed,
                    detail: "README.md".into(),
                },
                ToolCallActivity {
                    id: "grep-1".into(),
                    name: "grep".into(),
                    status: ToolStatus::Error,
                    detail: "TODO".into(),
                },
            ])
        );
    }

    #[test]
    fn to_tool_activity_execute_sin_datos_no_inventa_campos() {
        let activity = to_tool_activity(
            &part(json!({ "name": "execute", "state": { "status": "running", "input": {} } })),
            0,
        );
        assert_eq!(activity.code, None);
        assert_eq!(activity.result, None);
        assert_eq!(activity.calls, None);
        assert_eq!(activity.truncated, None);
    }

    #[test]
    fn to_tool_activity_todowrite_completado_adjunta_lista() {
        let todos = json!([
            { "content": "Leer", "status": "completed" },
            { "content": "Escribir", "status": "pending" }
        ]);
        let activity = to_tool_activity(
            &part(json!({
                "id": "todo-1",
                "name": "todowrite",
                "state": { "status": "completed", "input": { "todos": todos } }
            })),
            0,
        );
        assert_eq!(
            activity.todos,
            Some(Some(vec![
                AgentTodo {
                    content: "Leer".into(),
                    status: TodoStatus::Completed,
                },
                AgentTodo {
                    content: "Escribir".into(),
                    status: TodoStatus::Pending,
                },
            ]))
        );
    }

    #[test]
    fn to_tool_activity_todowrite_no_completado_o_invalido() {
        let running = to_tool_activity(
            &part(json!({
                "name": "todowrite",
                "state": { "status": "running", "input": { "todos": [] } }
            })),
            0,
        );
        assert_eq!(running.todos, None);
        let invalid = to_tool_activity(
            &part(json!({
                "name": "todowrite",
                "state": { "status": "completed", "input": {} }
            })),
            0,
        );
        assert_eq!(invalid.todos, Some(None));
        let bash = to_tool_activity(
            &part(json!({
                "name": "bash",
                "state": { "status": "completed", "input": {} }
            })),
            0,
        );
        assert_eq!(bash.todos, None);
    }

    #[test]
    fn to_chat_messages_mapea_usuario_y_asistente() {
        let assistant = raw(json!({
            "type": "assistant",
            "id": "a1",
            "content": [
                { "type": "text", "text": "respuesta" },
                { "type": "reasoning", "text": "pensando" },
                {
                    "type": "tool",
                    "id": "t1",
                    "name": "bash",
                    "state": { "status": "completed", "input": { "command": "ls" } }
                }
            ],
            "model": { "providerID": "anthropic", "id": "claude" },
            "agent": "build",
            "time": { "created": 200, "completed": 900 }
        }));
        let user = raw(json!({
            "type": "user",
            "id": "u1",
            "text": "hola",
            "time": { "created": 100 }
        }));
        let messages = to_chat_messages(&[assistant, user]);
        assert_eq!(messages.len(), 2);
        assert_eq!(
            messages[0],
            ChatMessage {
                id: "u1".into(),
                role: ChatRole::User,
                text: "hola".into(),
                reasoning: String::new(),
                tools: Vec::new(),
                model: None,
                agent: None,
                created: 100,
                completed: None,
            }
        );
        assert_eq!(
            messages[1],
            ChatMessage {
                id: "a1".into(),
                role: ChatRole::Assistant,
                text: "respuesta".into(),
                reasoning: "pensando".into(),
                tools: vec![ToolActivity {
                    id: "t1".into(),
                    name: "bash".into(),
                    status: ToolStatus::Completed,
                    detail: "ls".into(),
                    todos: None,
                    code: None,
                    result: None,
                    calls: None,
                    truncated: None,
                }],
                model: Some(MessageModel {
                    provider_id: "anthropic".into(),
                    id: "claude".into(),
                }),
                agent: Some("build".into()),
                created: 200,
                completed: Some(900),
            }
        );
    }

    #[test]
    fn to_chat_messages_ordena_por_created_ascendente() {
        let assistant = raw(json!({
            "type": "assistant",
            "id": "a1",
            "content": [{ "type": "text", "text": "respuesta" }],
            "time": { "created": 200 }
        }));
        let user = raw(json!({ "type": "user", "id": "u1", "time": { "created": 100 } }));
        let late = raw(json!({ "type": "user", "id": "u2", "text": "tarde", "time": { "created": 300 } }));
        let ids: Vec<String> = to_chat_messages(&[late, assistant, user])
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, vec!["u1", "a1", "u2"]);
    }

    #[test]
    fn to_chat_messages_une_parts_de_text_y_reasoning() {
        let multi = raw(json!({
            "type": "assistant",
            "id": "a2",
            "content": [
                { "type": "text", "text": " uno " },
                { "type": "text", "text": "dos " },
                { "type": "reasoning", "text": " r1 " },
                { "type": "reasoning", "text": "r2 " }
            ]
        }));
        let messages = to_chat_messages(&[multi]);
        assert_eq!(messages[0].text, "uno \n\ndos");
        assert_eq!(messages[0].reasoning, "r1 \n\nr2");
    }

    #[test]
    fn to_chat_messages_descarta_asistente_vacio() {
        let empty = raw(json!({ "type": "assistant", "id": "a3", "content": [] }));
        let only_spaces = raw(json!({
            "type": "assistant",
            "id": "a4",
            "content": [{ "type": "text", "text": "   " }]
        }));
        assert!(to_chat_messages(&[empty, only_spaces]).is_empty());
    }

    #[test]
    fn to_chat_messages_ignora_tipos_desconocidos() {
        let system = raw(json!({ "type": "system", "id": "s1" }));
        assert!(to_chat_messages(&[system]).is_empty());
    }

    #[test]
    fn to_chat_messages_defaults() {
        let bare = raw(json!({ "type": "user", "id": "u3" }));
        let mapped = to_chat_messages(&[bare]);
        assert_eq!(
            mapped[0],
            ChatMessage {
                id: "u3".into(),
                role: ChatRole::User,
                text: String::new(),
                reasoning: String::new(),
                tools: Vec::new(),
                model: None,
                agent: None,
                created: 0,
                completed: None,
            }
        );
        let odd_agent = raw(json!({
            "type": "assistant",
            "id": "a5",
            "content": [{ "type": "text", "text": "x" }],
            "agent": 42
        }));
        let mapped = to_chat_messages(&[odd_agent]);
        assert_eq!(mapped[0].agent, None);
        assert_eq!(mapped[0].model, None);
        assert_eq!(mapped[0].completed, None);
    }

    fn message(id: &str, created: i64, text: &str) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            role: ChatRole::User,
            text: text.into(),
            reasoning: String::new(),
            tools: Vec::new(),
            model: None,
            agent: None,
            created,
            completed: None,
        }
    }

    #[test]
    fn replace_chat_message_id_cambia_el_id_sin_mutar() {
        let current = vec![message("local-1", 100, "hola"), message("a1", 200, "respuesta")];
        let replaced = replace_chat_message_id(&current, "local-1", "srv-1");
        assert_eq!(
            replaced.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["srv-1", "a1"]
        );
        assert_eq!(replaced[0].text, "hola");
        assert_eq!(current[0].id, "local-1");
    }

    #[test]
    fn replace_chat_message_id_devuelve_igual_si_no_encuentra_o_coincide() {
        let current = vec![message("local-1", 100, "hola")];
        assert_eq!(replace_chat_message_id(&current, "otro", "srv-1"), current);
        assert_eq!(
            replace_chat_message_id(&current, "local-1", "local-1"),
            current
        );
    }

    #[test]
    fn merge_chat_messages_anade_y_conserva_orden() {
        let current = vec![message("u1", 100, "u1"), message("a1", 200, "a1")];
        let merged = merge_chat_messages(&current, &[message("u2", 300, "u2")]);
        assert_eq!(
            merged.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["u1", "a1", "u2"]
        );
    }

    #[test]
    fn merge_chat_messages_sustituye_por_id() {
        let current = vec![message("a1", 200, "parcial")];
        let merged = merge_chat_messages(&current, &[message("a1", 200, "final")]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].text, "final");
    }

    #[test]
    fn merge_chat_messages_sin_nuevos_devuelve_igual() {
        let current = vec![message("u1", 100, "u1")];
        assert_eq!(merge_chat_messages(&current, &[]), current);
    }
}
