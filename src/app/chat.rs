//! Chat básico del workspace: sesiones, historial, envío y solicitudes
//! pendientes (permisos/formularios) contra el servidor opencode activo.

use serde_json::Value;

use crate::core::chat_client::{ChatClient, EventStream};
use crate::core::commands::lifecycle;
use crate::core::domain::chat::{
    AgentForm, ChatMessage, ChatRole, ChatStreamState, DEFAULT_GOAL_TURNS, EditGoalInput,
    FormAnswer, FormFieldKind, FormValue, Goal, GoalCreateInput, GoalStatus, InlineSpan,
    MarkdownBlock, PermissionDecision, PermissionRequest, SessionExportFormat, SessionSummary,
    create_goal, create_session_file, default_form_answer, edit_goal, form_field_label,
    is_form_answer_complete, parse_goal, parse_markdown, pause_goal, permission_message, plain_text,
    permission_resources, permission_title, sanitize_transfer, serialize_session_file,
    serialize_goal, session_to_markdown, suggested_session_file_name, visible_form_fields,
};
use crate::core::model::{ServerInfo, Workspace};
use crate::core::state::AppState;
use crate::{ChatFormItem, ChatMessageItem, ChatPermissionItem, ChatSessionItem};

pub const NO_SERVER_STATUS: &str = "El workspace no está arrancado. Inícialo para usar el chat.";

#[derive(Debug, Clone, Default)]
pub struct ChatSnapshot {
    pub workspace_id: String,
    /// Aviso de estado vacío (p. ej. servidor parado); vacío si hay conexión.
    pub status: String,
    pub sessions: Vec<SessionSummary>,
    pub active_session: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub permissions: Vec<PermissionRequest>,
    pub forms: Vec<AgentForm>,
    pub goal: Option<Goal>,
}

pub fn session_goal_key(workspace_id: &str, session_id: &str) -> String {
    format!("{workspace_id}:{session_id}")
}

pub fn session_goal(state: &AppState, workspace_id: &str, session_id: &str) -> Option<Goal> {
    if session_id.trim().is_empty() {
        return None;
    }
    let raw = state.session_goal(&session_goal_key(workspace_id, session_id))?;
    parse_goal(Some(&raw))
}

pub fn goal_status_label(status: GoalStatus) -> &'static str {
    match status {
        GoalStatus::Active => "activo",
        GoalStatus::Paused => "pausado",
        GoalStatus::Done => "cumplido",
        GoalStatus::Blocked => "bloqueado",
        GoalStatus::Exhausted => "agotado",
    }
}

pub fn goal_summary(goal: Option<&Goal>) -> String {
    let Some(goal) = goal else {
        return String::new();
    };
    let mut summary = format!(
        "Objetivo {}: «{}» · {}/{} turnos",
        goal_status_label(goal.status),
        goal.text,
        goal.turns,
        goal.max_turns
    );
    if goal.cost > 0.0 {
        summary.push_str(&format!(" · ${:.3}", goal.cost));
    }
    summary
}

/// Crea o edita un objetivo a partir de los campos de texto de la UI.
pub fn build_goal(
    existing: Option<&Goal>,
    text: &str,
    max_turns: &str,
    max_cost: &str,
    now: i64,
) -> Result<Goal, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Escribe el objetivo de la sesión.".into());
    }
    let turns = match max_turns.trim() {
        "" => DEFAULT_GOAL_TURNS as f64,
        raw => raw
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or_else(|| "Los turnos máximos deben ser un número.".to_string())?,
    };
    let cost = match max_cost.trim() {
        "" => None,
        raw => {
            let value = raw
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value >= 0.0)
                .ok_or_else(|| "El coste máximo debe ser un número positivo.".to_string())?;
            Some(value)
        }
    };
    Ok(match existing {
        Some(goal) => edit_goal(
            goal,
            &EditGoalInput {
                text: text.to_string(),
                max_turns: turns,
                max_cost: cost,
                now,
            },
        ),
        None => create_goal(&GoalCreateInput {
            text: text.to_string(),
            max_turns: Some(turns),
            max_cost: cost,
            now,
            session_cost: None,
        }),
    })
}

/// Pausa el objetivo activo de la sesión (p. ej. al parar el turno a mano).
pub fn pause_session_goal(
    state: &AppState,
    workspace_id: &str,
    session_id: &str,
    now: i64,
) -> Result<Option<Goal>, String> {
    let Some(goal) = session_goal(state, workspace_id, session_id) else {
        return Ok(None);
    };
    if goal.status != GoalStatus::Active {
        return Ok(Some(goal));
    }
    let paused = pause_goal(&goal, now);
    state.set_session_goal(
        &session_goal_key(workspace_id, session_id),
        Some(serialize_goal(&paused)),
    )?;
    Ok(Some(paused))
}

struct ReadyChat {
    workspace: Workspace,
    server: ServerInfo,
}

enum ChatContext {
    Ready(Box<ReadyChat>),
    NoServer { workspace_id: String },
}

fn resolve_context(state: &AppState, workspace_id: &str) -> Result<ChatContext, String> {
    let workspace = state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .iter()
        .find(|workspace| workspace.id == workspace_id)
        .cloned()
        .ok_or_else(|| format!("Workspace '{workspace_id}' no existe"))?;
    if workspace.project_path.trim().is_empty() {
        return Err(format!("El workspace '{workspace_id}' no tiene carpeta."));
    }
    let server = lifecycle::workspace_status(state)?
        .into_iter()
        .find(|server| server.workspace_id == workspace_id);
    match server {
        Some(server) => Ok(ChatContext::Ready(Box::new(ReadyChat { workspace, server }))),
        None => Ok(ChatContext::NoServer {
            workspace_id: workspace_id.to_string(),
        }),
    }
}

fn client_for(ready: &ReadyChat) -> Result<ChatClient, String> {
    ChatClient::from_server(&ready.server)
}

fn unavailable(workspace_id: &str) -> ChatSnapshot {
    ChatSnapshot {
        workspace_id: workspace_id.to_string(),
        status: NO_SERVER_STATUS.to_string(),
        ..ChatSnapshot::default()
    }
}

async fn fetch_details(
    client: &ChatClient,
    session_id: &str,
) -> Result<(Vec<ChatMessage>, Vec<PermissionRequest>, Vec<AgentForm>), String> {
    let (messages, permissions, forms) = tokio::join!(
        client.list_messages(session_id),
        client.list_permissions(session_id),
        client.list_forms(session_id),
    );
    Ok((messages?, permissions?, forms?))
}

async fn load_with_active(
    state: &AppState,
    client: &ChatClient,
    workspace_id: &str,
    directory: &str,
    active: Option<String>,
) -> Result<ChatSnapshot, String> {
    let sessions = client.list_sessions(directory).await?;
    let active = match active {
        Some(id) => Some(id),
        None => sessions.first().map(|session| session.id.clone()),
    };
    let mut snapshot = ChatSnapshot {
        workspace_id: workspace_id.to_string(),
        sessions,
        active_session: active.clone(),
        ..ChatSnapshot::default()
    };
    if let Some(session_id) = active {
        snapshot.goal = session_goal(state, workspace_id, &session_id);
        let (messages, permissions, forms) = fetch_details(client, &session_id).await?;
        snapshot.messages = messages;
        snapshot.permissions = permissions;
        snapshot.forms = forms;
    }
    Ok(snapshot)
}

/// Carga sesiones y, si hay una seleccionada (o alguna disponible), su
/// historial y solicitudes pendientes.
pub async fn refresh_chat(
    state: &AppState,
    workspace_id: &str,
    selected_session: Option<&str>,
) -> Result<ChatSnapshot, String> {
    let ready = match resolve_context(state, workspace_id)? {
        ChatContext::Ready(ready) => *ready,
        ChatContext::NoServer { workspace_id } => return Ok(unavailable(&workspace_id)),
    };
    let client = client_for(&ready)?;
    let directory = ready.workspace.project_path.clone();
    let sessions = client.list_sessions(&directory).await?;
    let active = selected_session
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .filter(|id| sessions.iter().any(|session| session.id == *id))
        .map(str::to_string)
        .or_else(|| sessions.first().map(|session| session.id.clone()));
    let mut snapshot = ChatSnapshot {
        workspace_id: workspace_id.to_string(),
        sessions,
        active_session: active.clone(),
        ..ChatSnapshot::default()
    };
    if let Some(session_id) = active {
        snapshot.goal = session_goal(state, workspace_id, &session_id);
        let (messages, permissions, forms) = fetch_details(&client, &session_id).await?;
        snapshot.messages = messages;
        snapshot.permissions = permissions;
        snapshot.forms = forms;
    }
    Ok(snapshot)
}

/// Crea una sesión nueva con el título derivado del workspace y el modelo
/// configurado, y la deja activa.
pub async fn create_chat_session(
    state: &AppState,
    workspace_id: &str,
) -> Result<ChatSnapshot, String> {
    let ready = match resolve_context(state, workspace_id)? {
        ChatContext::Ready(ready) => *ready,
        ChatContext::NoServer { workspace_id } => return Ok(unavailable(&workspace_id)),
    };
    let client = client_for(&ready)?;
    let directory = ready.workspace.project_path.clone();
    let title = format!("Chat · {}", ready.workspace.name);
    let created = client
        .create_session(&directory, &title, ready.workspace.model.as_deref())
        .await?;
    let mut sessions = client.list_sessions(&directory).await?;
    if !sessions.iter().any(|session| session.id == created.id) {
        sessions.insert(0, created.clone());
    }
    let mut snapshot = ChatSnapshot {
        workspace_id: workspace_id.to_string(),
        sessions,
        active_session: Some(created.id.clone()),
        ..ChatSnapshot::default()
    };
    snapshot.goal = session_goal(state, workspace_id, &created.id);
    let (messages, permissions, forms) = fetch_details(&client, &created.id).await?;
    snapshot.messages = messages;
    snapshot.permissions = permissions;
    snapshot.forms = forms;
    Ok(snapshot)
}

/// Envía un mensaje y recarga el historial y las solicitudes de la sesión.
pub async fn send_chat_message(
    state: &AppState,
    workspace_id: &str,
    session_id: &str,
    text: &str,
) -> Result<ChatSnapshot, String> {
    let ready = match resolve_context(state, workspace_id)? {
        ChatContext::Ready(ready) => *ready,
        ChatContext::NoServer { workspace_id } => return Ok(unavailable(&workspace_id)),
    };
    let client = client_for(&ready)?;
    apply_reasoning_variant(&client, state, session_id).await?;
    apply_response_style(&client, state, session_id).await?;
    client.send_message(session_id, text).await?;
    load_with_active(
        state,
        &client,
        workspace_id,
        &ready.workspace.project_path,
        Some(session_id.to_string()),
    )
    .await
}

const RESPONSE_STYLE_KEY: &str = "opentemplates.response-style";

async fn apply_reasoning_variant(
    client: &ChatClient,
    state: &AppState,
    session_id: &str,
) -> Result<(), String> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .clone();
    let variant = crate::core::domain::chat::reasoning_variant::selected(
        settings.reasoning_variant.as_deref(),
    );
    client.set_session_variant(session_id, variant).await
}

/// Sincroniza la instrucción de estilo de respuesta con la sesión actual.
/// Si está desactivado, elimina la entrada previa sin bloquear el envío.
async fn apply_response_style(
    client: &ChatClient,
    state: &AppState,
    session_id: &str,
) -> Result<(), String> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .clone();
    let instruction = crate::core::domain::chat::response_style::instruction_for(
        settings.response_style.as_deref(),
        settings.response_style_custom.as_deref(),
    );
    match instruction {
        Some(text) => {
            client
                .put_instruction_entry(
                    session_id,
                    RESPONSE_STYLE_KEY,
                    serde_json::Value::String(text),
                )
                .await
        }
        None => {
            let _ = client
                .delete_instruction_entry(session_id, RESPONSE_STYLE_KEY)
                .await;
            Ok(())
        }
    }
}

pub fn parse_permission_decision(raw: &str) -> Result<PermissionDecision, String> {
    match raw.trim() {
        "once" => Ok(PermissionDecision::Once),
        "always" => Ok(PermissionDecision::Always),
        "reject" => Ok(PermissionDecision::Reject),
        other => Err(format!("Decisión de permiso desconocida: '{other}'")),
    }
}

/// Responde un permiso y recarga el estado de la sesión.
pub async fn reply_chat_permission(
    state: &AppState,
    workspace_id: &str,
    session_id: &str,
    request_id: &str,
    decision: &str,
    note: Option<&str>,
) -> Result<ChatSnapshot, String> {
    let decision = parse_permission_decision(decision)?;
    let ready = match resolve_context(state, workspace_id)? {
        ChatContext::Ready(ready) => *ready,
        ChatContext::NoServer { workspace_id } => return Ok(unavailable(&workspace_id)),
    };
    let client = client_for(&ready)?;
    client
        .reply_permission(session_id, request_id, decision, note)
        .await?;
    load_with_active(
        state,
        &client,
        workspace_id,
        &ready.workspace.project_path,
        Some(session_id.to_string()),
    )
    .await
}

/// Convierte la respuesta JSON opcional del formulario en claves del dominio.
pub fn parse_form_answer_json(raw: &str) -> Result<FormAnswer, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(FormAnswer::new());
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|error| format!("La respuesta del formulario no es JSON válido: {error}"))?;
    let Value::Object(map) = value else {
        return Err(
            "La respuesta del formulario debe ser un objeto JSON { \"campo\": valor }.".into(),
        );
    };
    let mut answer = FormAnswer::new();
    for (key, value) in map {
        let converted = match value {
            Value::String(text) => FormValue::String(text),
            Value::Number(number) => FormValue::Number(
                number
                    .as_f64()
                    .ok_or_else(|| format!("El valor de '{key}' no es un número válido"))?,
            ),
            Value::Bool(flag) => FormValue::Bool(flag),
            Value::Array(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    match item {
                        Value::String(text) => values.push(text),
                        _ => {
                            return Err(format!("El campo '{key}' debe ser una lista de textos"));
                        }
                    }
                }
                FormValue::Strings(values)
            }
            Value::Null => continue,
            _ => {
                return Err(format!(
                    "El campo '{key}' debe ser texto, número, booleano o lista de textos"
                ));
            }
        };
        answer.insert(key, converted);
    }
    Ok(answer)
}

fn merge_form_answer(form: &AgentForm, overrides: FormAnswer) -> Result<FormAnswer, String> {
    let mut answer = default_form_answer(form);
    for (key, value) in overrides {
        answer.insert(key, value);
    }
    if !is_form_answer_complete(form, &answer) {
        let labels = visible_form_fields(form, &answer)
            .into_iter()
            .filter(|field| field.required)
            .map(form_field_label)
            .collect::<Vec<_>>();
        if labels.is_empty() {
            return Err("Faltan campos obligatorios en el formulario.".into());
        }
        return Err(format!(
            "Faltan campos obligatorios en el formulario: {}",
            labels.join(", ")
        ));
    }
    Ok(answer)
}

/// Responde un formulario pendiente combinando sus valores por defecto con el
/// JSON opcional indicado por el usuario.
pub async fn reply_chat_form(
    state: &AppState,
    workspace_id: &str,
    session_id: &str,
    form_id: &str,
    answer_json: &str,
) -> Result<ChatSnapshot, String> {
    let overrides = parse_form_answer_json(answer_json)?;
    let ready = match resolve_context(state, workspace_id)? {
        ChatContext::Ready(ready) => *ready,
        ChatContext::NoServer { workspace_id } => return Ok(unavailable(&workspace_id)),
    };
    let client = client_for(&ready)?;
    let forms = client.list_forms(session_id).await?;
    let form = forms
        .iter()
        .find(|form| form.id == form_id)
        .ok_or_else(|| "El formulario ya no está pendiente.".to_string())?;
    let answer = merge_form_answer(form, overrides)?;
    client.reply_form(session_id, form_id, &answer).await?;
    load_with_active(
        state,
        &client,
        workspace_id,
        &ready.workspace.project_path,
        Some(session_id.to_string()),
    )
    .await
}

/// Cancela un formulario pendiente y recarga el estado de la sesión.
pub async fn cancel_chat_form(
    state: &AppState,
    workspace_id: &str,
    session_id: &str,
    form_id: &str,
) -> Result<ChatSnapshot, String> {
    let ready = match resolve_context(state, workspace_id)? {
        ChatContext::Ready(ready) => *ready,
        ChatContext::NoServer { workspace_id } => return Ok(unavailable(&workspace_id)),
    };
    let client = client_for(&ready)?;
    client
        .cancel_form(session_id, form_id, Some("cancelado por el usuario"))
        .await?;
    load_with_active(
        state,
        &client,
        workspace_id,
        &ready.workspace.project_path,
        Some(session_id.to_string()),
    )
    .await
}

/// Interrumpe el turno en curso de la sesión activa en el servidor.
pub async fn interrupt_chat_session(
    state: &AppState,
    workspace_id: &str,
    session_id: &str,
) -> Result<(), String> {
    if session_id.trim().is_empty() {
        return Err("Selecciona o crea una sesión antes de parar el turno.".into());
    }
    let ready = match resolve_context(state, workspace_id)? {
        ChatContext::Ready(ready) => *ready,
        ChatContext::NoServer { .. } => return Err(NO_SERVER_STATUS.to_string()),
    };
    client_for(&ready)?.interrupt_session(session_id).await
}

/// Descarga la transferencia cruda de la sesión desde el servidor opencode.
pub async fn export_chat_session(
    state: &AppState,
    workspace_id: &str,
    session_id: &str,
) -> Result<Value, String> {
    if session_id.trim().is_empty() {
        return Err("Abre una sesión para poder exportarla.".into());
    }
    let ready = match resolve_context(state, workspace_id)? {
        ChatContext::Ready(ready) => *ready,
        ChatContext::NoServer { .. } => return Err(NO_SERVER_STATUS.to_string()),
    };
    client_for(&ready)?.export_session(session_id).await
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedSessionExport {
    pub contents: String,
    pub format: &'static str,
    pub suggested_name: String,
}

/// Prepara el contenido saneado de un export JSON o Markdown.
pub fn prepare_session_export(
    transfer: &Value,
    format: &str,
    title: &str,
    now_ms: i64,
) -> Result<PreparedSessionExport, String> {
    let clean = sanitize_transfer(transfer);
    let (contents, format_key, export_format) = match format.trim() {
        "markdown" => (
            session_to_markdown(&clean),
            "markdown",
            SessionExportFormat::Markdown,
        ),
        "json" | "" => (
            serialize_session_file(&create_session_file(&clean, true, now_ms)),
            "json",
            SessionExportFormat::Json,
        ),
        other => return Err(format!("Formato de sesión desconocido: {other}")),
    };
    Ok(PreparedSessionExport {
        contents,
        format: format_key,
        suggested_name: suggested_session_file_name(title, now_ms, export_format),
    })
}

pub fn session_items(sessions: &[SessionSummary]) -> Vec<ChatSessionItem> {
    sessions
        .iter()
        .map(|session| {
            let mut detail = session
                .profile
                .as_ref()
                .map(|profile| format!("Perfil: {}", profile.name))
                .unwrap_or_else(|| "Sin perfil".to_string());
            if session.archived {
                detail.push_str(" · archivada");
            }
            ChatSessionItem {
                id: session.id.as_str().into(),
                title: session.title.as_str().into(),
                detail: detail.into(),
            }
        })
        .collect()
}

fn tool_status_label(status: &crate::core::domain::chat::ToolStatus) -> &'static str {
    match status {
        crate::core::domain::chat::ToolStatus::Running => "en curso",
        crate::core::domain::chat::ToolStatus::Completed => "ok",
        crate::core::domain::chat::ToolStatus::Error => "error",
    }
}

fn message_detail(message: &ChatMessage) -> String {
    let mut detail_lines = Vec::new();
    if !message.reasoning.trim().is_empty() {
        detail_lines.push(format!("Razonamiento: {}", message.reasoning.trim()));
    }
    if !message.tools.is_empty() {
        let tools = message
            .tools
            .iter()
            .map(|tool| {
                let state = tool_status_label(&tool.status);
                if tool.detail.trim().is_empty() {
                    format!("{} ({state})", tool.name)
                } else {
                    format!("{}: {} ({state})", tool.name, tool.detail.trim())
                }
            })
            .collect::<Vec<_>>()
            .join(" · ");
        detail_lines.push(format!("Herramientas: {tools}"));
    }
    detail_lines.join("\n")
}

pub fn message_items(messages: &[ChatMessage]) -> Vec<ChatMessageItem> {
    messages
        .iter()
        .map(|message| {
            let (role, author) = match message.role {
                ChatRole::User => ("user", "Tú"),
                ChatRole::Assistant => ("assistant", "Asistente"),
            };
            ChatMessageItem {
                id: message.id.as_str().into(),
                role: role.into(),
                author: author.into(),
                text: message.text.as_str().into(),
                detail: message_detail(message).into(),
            }
        })
        .collect()
}

/// Bloque de markdown ya resuelto a datos planos (sin tipos de Slint para poder
/// generarlo fuera del hilo de UI).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatBlockData {
    pub id: String,
    pub role: String,
    pub author: String,
    pub kind: String,
    pub prefix: String,
    pub text: String,
    /// Markdown reconstruido a partir de los spans del parser para pintarlo
    /// con `StyledText` (con el énfasis ya resuelto).
    pub markdown: String,
    pub language: String,
    pub level: i32,
    pub detail: String,
    pub first: bool,
    pub streaming: bool,
}

fn escape_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(
            ch,
            '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>' | '&' | '#' | '|' | '~'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn code_span(text: &str) -> String {
    let mut longest = 0;
    let mut current = 0;
    for ch in text.chars() {
        if ch == '`' {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    let delimiter = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{delimiter}{pad}{text}{pad}{delimiter}")
}

fn spans_to_markdown(spans: &[InlineSpan]) -> String {
    let mut out = String::new();
    for span in spans {
        let mut content = if span.code {
            code_span(&span.text)
        } else {
            escape_markdown(&span.text)
        };
        if span.italic {
            content = format!("*{content}*");
        }
        if span.bold {
            content = format!("**{content}**");
        }
        if let Some(link) = &span.link {
            content = format!("[{content}]({link})");
        }
        out.push_str(&content);
    }
    out
}

fn role_author(role: ChatRole) -> (&'static str, &'static str) {
    match role {
        ChatRole::User => ("user", "Tú"),
        ChatRole::Assistant => ("assistant", "Asistente"),
    }
}

struct BlockFields {
    kind: &'static str,
    prefix: String,
    text: String,
    markdown: String,
    language: String,
    level: i32,
    detail: String,
}

fn push_block(
    out: &mut Vec<ChatBlockData>,
    message: &ChatMessage,
    streaming: bool,
    fields: BlockFields,
) {
    let BlockFields {
        kind,
        prefix,
        text,
        markdown,
        language,
        level,
        detail,
    } = fields;
    let (role, author) = role_author(message.role);
    let first = out
        .iter()
        .rev()
        .take_while(|block| block.id == message.id)
        .count()
        == 0;
    out.push(ChatBlockData {
        id: message.id.clone(),
        role: role.to_string(),
        author: author.to_string(),
        kind: kind.to_string(),
        prefix,
        text,
        markdown,
        language,
        level,
        detail: if first { detail } else { String::new() },
        first,
        streaming,
    });
}

fn message_blocks(message: &ChatMessage, streaming: bool, out: &mut Vec<ChatBlockData>) {
    let detail = message_detail(message);
    let blocks = parse_markdown(&message.text);
    let start_len = out.len();
    if blocks.is_empty() {
        push_block(
            out,
            message,
            streaming,
            BlockFields {
                kind: "paragraph",
                prefix: String::new(),
                text: String::new(),
                markdown: String::new(),
                language: String::new(),
                level: 0,
                detail,
            },
        );
        return;
    }
    for block in blocks {
        match block {
            MarkdownBlock::Paragraph(spans) => {
                let text = plain_text(&spans);
                let markdown = spans_to_markdown(&spans);
                push_block(
                    out,
                    message,
                    streaming,
                    BlockFields {
                        kind: "paragraph",
                        prefix: String::new(),
                        text,
                        markdown,
                        language: String::new(),
                        level: 0,
                        detail: detail.clone(),
                    },
                );
            }
            MarkdownBlock::Heading { level, spans } => {
                let text = plain_text(&spans);
                let markdown = spans_to_markdown(&spans);
                push_block(
                    out,
                    message,
                    streaming,
                    BlockFields {
                        kind: "heading",
                        prefix: String::new(),
                        text,
                        markdown,
                        language: String::new(),
                        level: i32::from(level),
                        detail: detail.clone(),
                    },
                );
            }
            MarkdownBlock::List { ordered, items } => {
                for (index, spans) in items.into_iter().enumerate() {
                    let prefix = if ordered {
                        format!("{}.", index + 1)
                    } else {
                        "•".to_string()
                    };
                    let text = plain_text(&spans);
                    let markdown = spans_to_markdown(&spans);
                    push_block(
                        out,
                        message,
                        streaming,
                        BlockFields {
                            kind: "list-item",
                            prefix,
                            text,
                            markdown,
                            language: String::new(),
                            level: 0,
                            detail: detail.clone(),
                        },
                    );
                }
            }
            MarkdownBlock::Code { language, code } => {
                let markdown = escape_markdown(&code);
                push_block(
                    out,
                    message,
                    streaming,
                    BlockFields {
                        kind: "code",
                        prefix: String::new(),
                        text: code,
                        markdown,
                        language,
                        level: 0,
                        detail: detail.clone(),
                    },
                );
            }
            MarkdownBlock::Quote(spans) => {
                let text = plain_text(&spans);
                let markdown = spans_to_markdown(&spans);
                push_block(
                    out,
                    message,
                    streaming,
                    BlockFields {
                        kind: "quote",
                        prefix: "│".to_string(),
                        text,
                        markdown,
                        language: String::new(),
                        level: 0,
                        detail: detail.clone(),
                    },
                );
            }
            MarkdownBlock::Rule => {
                push_block(
                    out,
                    message,
                    streaming,
                    BlockFields {
                        kind: "rule",
                        prefix: String::new(),
                        text: String::new(),
                        markdown: String::new(),
                        language: String::new(),
                        level: 0,
                        detail: detail.clone(),
                    },
                );
            }
            MarkdownBlock::Table { head, rows } => {
                let join_cells = |cells: &[Vec<InlineSpan>]| {
                    cells
                        .iter()
                        .map(|cell| plain_text(cell))
                        .collect::<Vec<_>>()
                        .join("  │  ")
                };
                let head_text = join_cells(&head);
                push_block(
                    out,
                    message,
                    streaming,
                    BlockFields {
                        kind: "table",
                        prefix: String::new(),
                        text: head_text.clone(),
                        markdown: escape_markdown(&head_text),
                        language: String::new(),
                        level: 0,
                        detail: detail.clone(),
                    },
                );
                for row in rows {
                    let mut cells = row;
                    while cells.len() < head.len() {
                        cells.push(Vec::new());
                    }
                    let row_text = join_cells(&cells);
                    push_block(
                        out,
                        message,
                        streaming,
                        BlockFields {
                            kind: "table",
                            prefix: String::new(),
                            text: row_text.clone(),
                            markdown: escape_markdown(&row_text),
                            language: String::new(),
                            level: 0,
                            detail: String::new(),
                        },
                    );
                }
            }
        }
    }
    // Asegura que el detalle solo vaya en el primer bloque del mensaje.
    for block in &mut out[start_len + 1..] {
        block.detail.clear();
    }
}

/// Convierte mensajes en bloques de markdown para Slint, conservando el
/// encabezado (autor y detalle) en el primer bloque de cada mensaje.
pub fn block_data(messages: &[ChatMessage], streaming: bool) -> Vec<ChatBlockData> {
    let mut out = Vec::new();
    for message in messages {
        message_blocks(message, streaming, &mut out);
    }
    out
}

/// Mensajes sintéticos del turno en curso a partir del estado del stream.
pub fn streaming_messages(state: &ChatStreamState) -> Vec<ChatMessage> {
    state
        .streaming
        .iter()
        .enumerate()
        .map(|(index, part)| {
            let text = if part.text.is_empty()
                && part.reasoning.is_empty()
                && state.busy
            {
                "…".to_string()
            } else {
                part.text.clone()
            };
            ChatMessage {
                id: format!("stream-{index}-{}", part.id),
                role: ChatRole::Assistant,
                text,
                reasoning: part.reasoning.clone(),
                tools: Vec::new(),
                model: None,
                agent: None,
                created: 0,
                completed: None,
            }
        })
        .collect()
}

pub fn streaming_block_data(state: &ChatStreamState) -> Vec<ChatBlockData> {
    block_data(&streaming_messages(state), true)
}

/// Abre el stream SSE del workspace si tiene servidor activo.
pub async fn open_chat_event_stream(
    state: &AppState,
    workspace_id: &str,
) -> Result<Option<EventStream>, String> {
    let ready = match resolve_context(state, workspace_id)? {
        ChatContext::Ready(ready) => *ready,
        ChatContext::NoServer { .. } => return Ok(None),
    };
    let client = client_for(&ready)?;
    client.event_stream().await.map(Some)
}

pub fn permission_items(requests: &[PermissionRequest]) -> Vec<ChatPermissionItem> {
    requests
        .iter()
        .map(|request| {
            let mut lines = Vec::new();
            if let Some(message) = permission_message(request) {
                lines.push(message);
            }
            let resources = permission_resources(request);
            if !resources.is_empty() {
                lines.push(resources.join(", "));
            }
            ChatPermissionItem {
                id: request.id.as_str().into(),
                title: permission_title(request).into(),
                detail: lines.join("\n").into(),
            }
        })
        .collect()
}

fn options_text(options: &[crate::core::domain::chat::FormOption]) -> String {
    options
        .iter()
        .map(|option| format!("{}={}", option.value, option.label))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn form_items(forms: &[AgentForm]) -> Vec<ChatFormItem> {
    forms
        .iter()
        .map(|form| {
            let defaults = default_form_answer(form);
            let mut lines = Vec::new();
            for field in visible_form_fields(form, &defaults) {
                let required = if field.required { " *" } else { "" };
                let kind = match &field.kind {
                    FormFieldKind::String { options, .. } if !options.is_empty() => {
                        format!("opciones: {}", options_text(options))
                    }
                    FormFieldKind::String { .. } => "texto".to_string(),
                    FormFieldKind::Number { integer, .. } => {
                        if *integer {
                            "entero".into()
                        } else {
                            "número".into()
                        }
                    }
                    FormFieldKind::Boolean { .. } => "sí/no".to_string(),
                    FormFieldKind::Multiselect { options, .. } => {
                        format!("múltiple: {}", options_text(options))
                    }
                    FormFieldKind::External { url } => format!("enlace: {url}"),
                };
                lines.push(format!(
                    "- {}{} ({kind})",
                    form_field_label(field),
                    required
                ));
            }
            if lines.is_empty() {
                lines.push("Sin campos visibles.".into());
            }
            ChatFormItem {
                id: form.id.as_str().into(),
                title: form.title.as_str().into(),
                detail: lines.join("\n").into(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::chat::{
        ChatRole, FormConditionValue, FormField, FormWhen, FormWhenOp, PermissionSource,
        ToolActivity, ToolStatus,
    };

    #[test]
    fn parsea_respuestas_json_del_formulario() {
        assert!(parse_form_answer_json("  ").unwrap().is_empty());
        let answer = parse_form_answer_json(
            r#"{ "entorno": "prod", "puerto": 3000, "acepto": true, "tags": ["a", "b"] }"#,
        )
        .unwrap();
        assert_eq!(answer["entorno"], FormValue::String("prod".into()));
        assert_eq!(answer["puerto"], FormValue::Number(3000.0));
        assert_eq!(answer["acepto"], FormValue::Bool(true));
        assert_eq!(
            answer["tags"],
            FormValue::Strings(vec!["a".into(), "b".into()])
        );
        assert!(parse_form_answer_json("[]").is_err());
        assert!(parse_form_answer_json(r#"{"x": {"a": 1}}"#).is_err());
        assert!(parse_form_answer_json(r#"{"x": [1]}"#).is_err());
        assert!(parse_form_answer_json("{").is_err());
    }

    fn form_with_required(required: bool, default: Option<&str>) -> AgentForm {
        AgentForm {
            id: "f1".into(),
            session_id: "s1".into(),
            title: "Elige".into(),
            metadata: None,
            fields: vec![FormField {
                key: "entorno".into(),
                title: Some("Entorno".into()),
                description: None,
                required,
                hidden: false,
                when: Vec::new(),
                kind: FormFieldKind::String {
                    format: None,
                    min_length: None,
                    max_length: None,
                    pattern: None,
                    placeholder: None,
                    options: vec![crate::core::domain::chat::FormOption {
                        value: "dev".into(),
                        label: "Desarrollo".into(),
                        description: None,
                    }],
                    default: default.map(str::to_string),
                    custom: false,
                },
            }],
        }
    }

    #[test]
    fn valida_formulario_con_defaults_y_sobrescrituras() {
        let form = form_with_required(true, Some("dev"));
        let ok = merge_form_answer(&form, parse_form_answer_json("").unwrap()).unwrap();
        assert_eq!(ok["entorno"], FormValue::String("dev".into()));
        let err =
            merge_form_answer(&form_with_required(true, None), FormAnswer::new()).unwrap_err();
        assert!(err.contains("Entorno"));
        let ok = merge_form_answer(
            &form_with_required(true, None),
            parse_form_answer_json(r#"{"entorno": "prod"}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(ok["entorno"], FormValue::String("prod".into()));
    }

    #[test]
    fn mapea_sesiones_mensajes_permisos_y_formularios_para_slint() {
        let sessions = vec![SessionSummary {
            id: "s1".into(),
            title: "Chat de prueba".into(),
            created: 1,
            updated: 2,
            cost: 0.0,
            tokens: Default::default(),
            archived: false,
            profile: None,
        }];
        let items = session_items(&sessions);
        assert_eq!(items[0].id, "s1");
        assert_eq!(items[0].title, "Chat de prueba");
        assert_eq!(items[0].detail, "Sin perfil");

        let messages = vec![
            ChatMessage {
                id: "u1".into(),
                role: ChatRole::User,
                text: "hola".into(),
                reasoning: String::new(),
                tools: Vec::new(),
                model: None,
                agent: None,
                created: 1,
                completed: None,
            },
            ChatMessage {
                id: "a1".into(),
                role: ChatRole::Assistant,
                text: "respuesta".into(),
                reasoning: "pensado".into(),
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
                model: None,
                agent: None,
                created: 2,
                completed: Some(3),
            },
        ];
        let items = message_items(&messages);
        assert_eq!(items[0].role, "user");
        assert_eq!(items[0].author, "Tú");
        assert_eq!(items[1].author, "Asistente");
        assert!(items[1].detail.contains("pensado"));
        assert!(items[1].detail.contains("bash: ls"));

        let permissions = vec![PermissionRequest {
            id: "p1".into(),
            session_id: "s1".into(),
            action: "bash".into(),
            resources: vec!["ls".into()],
            save: None,
            message: Some("Listar".into()),
            metadata: None,
            source: Some(PermissionSource {
                kind: "tool".into(),
                message_id: "m1".into(),
                id: "t1".into(),
            }),
        }];
        let items = permission_items(&permissions);
        assert_eq!(items[0].title, "Ejecutar un comando");
        assert!(items[0].detail.contains("Listar"));
        assert!(items[0].detail.contains("ls"));

        let hidden = FormField {
            key: "extra".into(),
            title: Some("Extra".into()),
            description: None,
            required: false,
            hidden: false,
            when: vec![FormWhen {
                key: "entorno".into(),
                op: FormWhenOp::Eq,
                value: FormConditionValue::String("prod".into()),
            }],
            kind: FormFieldKind::Boolean { default: None },
        };
        let mut form = form_with_required(true, None);
        form.fields.push(hidden);
        let items = form_items(&[form]);
        assert_eq!(items[0].title, "Elige");
        assert!(items[0].detail.contains("Entorno *"));
        assert!(items[0].detail.contains("dev=Desarrollo"));
        assert!(!items[0].detail.contains("Extra"));
    }

    #[test]
    fn convierte_mensajes_en_bloques_markdown_con_encabezado_y_detalle() {
        let message = ChatMessage {
            id: "m1".into(),
            role: ChatRole::Assistant,
            text: "# Título\n\nHola **mundo**\n\n- uno\n- `dos`\n\n```rust\nfn main() {}\n```".into(),
            reasoning: "pensado".into(),
            tools: Vec::new(),
            model: None,
            agent: None,
            created: 1,
            completed: Some(2),
        };
        let blocks = block_data(&[message], false);
        let kinds: Vec<&str> = blocks.iter().map(|block| block.kind.as_str()).collect();
        assert_eq!(
            kinds,
            vec!["heading", "paragraph", "list-item", "list-item", "code"]
        );
        assert!(blocks[0].first);
        assert!(blocks[0].detail.contains("pensado"));
        assert!(blocks[1..].iter().all(|block| block.detail.is_empty()));
        assert_eq!(blocks[0].level, 1);
        assert_eq!(blocks[1].text, "Hola mundo");
        assert!(blocks[1].markdown.contains("**mundo**"));
        assert_eq!(blocks[2].prefix, "•");
        assert_eq!(blocks[3].prefix, "•");
        assert_eq!(blocks[4].language, "rust");
        assert_eq!(blocks[4].text, "fn main() {}");
        assert!(blocks[4].markdown.contains("fn main() {}"));
    }

    #[test]
    fn mensaje_vacio_genera_un_bloque_para_conservar_autor() {
        let message = ChatMessage {
            id: "m1".into(),
            role: ChatRole::User,
            text: String::new(),
            reasoning: String::new(),
            tools: Vec::new(),
            model: None,
            agent: None,
            created: 1,
            completed: None,
        };
        let blocks = block_data(&[message], false);
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].first);
        assert_eq!(blocks[0].kind, "paragraph");
        assert_eq!(blocks[0].role, "user");
        assert_eq!(blocks[0].author, "Tú");
    }

    #[test]
    fn valida_y_construye_objetivos_editables() {
        let created = build_goal(None, "  deja los tests en verde ", "7", "1.5", 100).unwrap();
        assert_eq!(created.text, "deja los tests en verde");
        assert_eq!(created.status, GoalStatus::Active);
        assert_eq!(created.max_turns, 7);
        assert_eq!(created.max_cost, Some(1.5));
        assert_eq!(created.created_at, 100);

        let defaulted = build_goal(None, "meta", "", "", 200).unwrap();
        assert_eq!(defaulted.max_turns, DEFAULT_GOAL_TURNS);
        assert_eq!(defaulted.max_cost, None);

        let edited = build_goal(Some(&created), "otra meta", "30", "", 300).unwrap();
        assert_eq!(edited.text, "otra meta");
        assert_eq!(edited.max_turns, 20);
        assert_eq!(edited.max_cost, None);
        assert_eq!(edited.created_at, 100);

        assert!(build_goal(None, "  ", "5", "", 0).is_err());
        assert!(build_goal(None, "x", "muchos", "", 0).is_err());
        assert!(build_goal(None, "x", "5", "-1", 0).is_err());
        assert!(build_goal(None, "x", "5", "caro", 0).is_err());
    }

    #[test]
    fn prepara_export_json_y_markdown_saneados() {
        let transfer = serde_json::json!({
            "info": {
                "id": "s1",
                "title": "Demo en /home/ana/proyecto",
                "location": { "directory": "/home/ana/proyecto" }
            },
            "messages": [
                { "id": "m1", "type": "user", "text": "clave sk-abcdefghijklmnopqrstuv" }
            ]
        });
        let json = prepare_session_export(&transfer, "json", "Demo", 1_700_000_000_000).unwrap();
        assert_eq!(json.format, "json");
        assert!(json.contents.contains("opentemplates.session"));
        assert!(json.contents.contains("<credencial>"));
        assert!(json.contents.contains("<ruta>"));
        assert!(!json.contents.contains("/home/ana"));
        assert!(json.suggested_name.starts_with("sesion-demo-"));
        assert!(json.suggested_name.ends_with(".json"));

        let md = prepare_session_export(&transfer, "markdown", "Demo", 1_700_000_000_000).unwrap();
        assert_eq!(md.format, "markdown");
        assert!(md.contents.starts_with("# Demo en <ruta>"));
        assert!(md.contents.contains("<credencial>"));
        assert!(md.suggested_name.starts_with("sesion-demo-"));
        assert!(md.suggested_name.ends_with(".md"));

        assert!(prepare_session_export(&transfer, "pdf", "Demo", 0).is_err());
    }

    #[test]
    fn resume_el_estado_del_objetivo_para_la_ui() {
        let goal = build_goal(None, "lint", "5", "0", 0).unwrap();
        let summary = goal_summary(Some(&goal));
        assert!(summary.contains("Objetivo activo: «lint»"));
        assert!(summary.contains("0/5 turnos"));
        assert_eq!(goal_summary(None), "");
    }

    #[test]
    fn streaming_mensajes_y_bloques_incrementales() {
        let mut state = crate::core::domain::chat::initial_chat_stream_state(Default::default());
        state.busy = true;
        state.streaming = vec![
            crate::core::domain::chat::StreamPart {
                id: "m1".into(),
                text: String::new(),
                reasoning: String::new(),
            },
            crate::core::domain::chat::StreamPart {
                id: "m2".into(),
                text: "hola **mundo**".into(),
                reasoning: "razono".into(),
            },
        ];
        let messages = streaming_messages(&state);
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].text, "…");
        assert_eq!(messages[1].text, "hola **mundo**");
        let blocks = streaming_block_data(&state);
        assert!(blocks.iter().all(|block| block.streaming));
        assert!(blocks.iter().any(|block| block.kind == "paragraph"));
        assert!(blocks.iter().any(|block| block.detail.contains("razono")));
        let paragraph = blocks
            .iter()
            .find(|block| block.text == "hola mundo")
            .expect("párrafo con énfasis");
        assert!(paragraph.markdown.contains("**mundo**"));

        state.busy = false;
        state.streaming[0].text = "listo".into();
        let messages = streaming_messages(&state);
        assert_eq!(messages[0].text, "listo");
    }
}
