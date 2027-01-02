//! Cliente HTTP mínimo del servidor opencode del workspace.
//!
//! Cubre lo necesario para el chat (W3 y W4): listar/crear sesiones,
//! leer/enviar mensajes, consultar/responder permisos y formularios y
//! suscribirse al flujo SSE de eventos del servidor. Los payloads se estrechan
//! en esta frontera para que el dominio de chat trabaje con sus propios
//! modelos.

use std::collections::VecDeque;
use std::time::Duration;

use serde_json::{Map, Value};

use crate::core::domain::chat::{
    AgentForm, ChatEvent, ChatMessage, FormAnswer, FormConditionValue, FormField, FormFieldKind,
    FormOption, FormWhen, FormWhenOp, ModelRef, PermissionDecision, PermissionRequest,
    PermissionSource, RawMessage, RawSessionSummary, SessionSummary, parse_model_ref,
    sort_sessions_by_recent, to_chat_messages, to_session_summaries,
};
use crate::core::model::ServerInfo;

/// Tiempo máximo de una petición al servidor local de opencode.
pub const CHAT_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone)]
pub struct ChatClient {
    base_url: String,
    password: String,
    http: reqwest::Client,
    /// Cliente sin timeout global para el stream SSE (que permanece abierto).
    stream_http: reqwest::Client,
}

impl ChatClient {
    pub fn new(base_url: impl Into<String>, password: impl Into<String>) -> Result<Self, String> {
        crate::core::catalog_http::ensure_tls_provider();
        let http = reqwest::Client::builder()
            .timeout(CHAT_TIMEOUT)
            .build()
            .map_err(|error| format!("No se pudo crear el cliente HTTP del chat: {error}"))?;
        let stream_http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| format!("No se pudo crear el cliente SSE del chat: {error}"))?;
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            password: password.into(),
            http,
            stream_http,
        })
    }

    /// Abre la suscripción SSE `/api/event` del servidor opencode.
    pub async fn event_stream(&self) -> Result<EventStream, String> {
        let url = format!("{}/api/event", self.base_url);
        let response = self
            .stream_http
            .get(&url)
            .basic_auth("opencode", Some(&self.password))
            .header(reqwest::header::ACCEPT, "text/event-stream")
            .send()
            .await
            .map_err(|error| {
                format!("No se pudo conectar al stream de eventos de opencode: {error}")
            })?;
        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(http_error("/api/event", status, &text));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !content_type.contains("text/event-stream") {
            return Err(format!(
                "El servidor opencode no devolvió un stream SSE text/event-stream en /api/event (Content-Type: '{content_type}')"
            ));
        }
        Ok(EventStream {
            response,
            decoder: SseDecoder::default(),
            pending: VecDeque::new(),
            done: false,
        })
    }

    pub fn from_server(server: &ServerInfo) -> Result<Self, String> {
        Self::new(server.base_url.clone(), server.password.clone())
    }

    async fn send_request(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<(reqwest::StatusCode, String), String> {
        let url = format!("{}{}", self.base_url, path);
        let mut request = self
            .http
            .request(method, &url)
            .basic_auth("opencode", Some(&self.password));
        if !query.is_empty() {
            request = request.query(query);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.map_err(|error| {
            format!("No se pudo conectar con el servidor opencode ({path}): {error}")
        })?;
        let status = response.status();
        let text = response.text().await.map_err(|error| {
            format!("No se pudo leer la respuesta del servidor opencode ({path}): {error}")
        })?;
        Ok((status, text))
    }

    async fn request_value(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<Value, String> {
        let (status, text) = self.send_request(method, path, query, body).await?;
        if !status.is_success() {
            return Err(http_error(path, status, &text));
        }
        parse_json_body(path, &text)
    }

    async fn request_optional_value(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Option<Value>, String> {
        let (status, text) = self.send_request(method, path, query, None).await?;
        if status.as_u16() == 404 || status.as_u16() == 405 {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(http_error(path, status, &text));
        }
        Ok(Some(parse_json_body(path, &text)?))
    }

    async fn request_empty(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<(), String> {
        let (status, text) = self.send_request(method, path, query, body).await?;
        if !status.is_success() {
            return Err(http_error(path, status, &text));
        }
        Ok(())
    }

    pub async fn list_sessions(&self, directory: &str) -> Result<Vec<SessionSummary>, String> {
        let value = self
            .request_value(
                reqwest::Method::GET,
                "/api/session",
                &[
                    ("directory", directory),
                    ("limit", "100"),
                    ("archived", "false"),
                ],
                None,
            )
            .await?;
        parse_sessions(value)
    }

    pub async fn create_session(
        &self,
        directory: &str,
        title: &str,
        model: Option<&str>,
    ) -> Result<SessionSummary, String> {
        let mut body = Map::new();
        body.insert(
            "location".to_string(),
            serde_json::json!({ "directory": directory }),
        );
        if !title.trim().is_empty() {
            body.insert("title".to_string(), Value::String(title.trim().to_string()));
        }
        if let Some(model) = crate::core::domain::chat::parse_model_ref(model) {
            body.insert(
                "model".to_string(),
                serde_json::json!({
                    "providerID": model.provider_id,
                    "id": model.id,
                }),
            );
        }
        let value = self
            .request_value(
                reqwest::Method::POST,
                "/api/session",
                &[],
                Some(Value::Object(body)),
            )
            .await?;
        parse_created_session(value)
    }

    /// Elimina una sesión recién creada si el guardado falla antes de usarla.
    pub async fn delete_session(&self, session_id: &str) -> Result<(), String> {
        let path = format!("/api/session/{}", encode_segment(session_id));
        self.request_empty(reqwest::Method::DELETE, &path, &[], None)
            .await
    }

    pub async fn list_messages(&self, session_id: &str) -> Result<Vec<ChatMessage>, String> {
        let path = format!("/api/session/{}/message", encode_segment(session_id));
        let value = self
            .request_value(
                reqwest::Method::GET,
                &path,
                &[("limit", "200"), ("order", "asc")],
                None,
            )
            .await?;
        let items = items_from(value, "mensajes")?;
        let raw = items
            .iter()
            .filter_map(parse_raw_message)
            .collect::<Vec<_>>();
        Ok(to_chat_messages(&raw))
    }

    /// Interrumpe el turno en curso de una sesión.
    pub async fn interrupt_session(&self, session_id: &str) -> Result<(), String> {
        let path = format!("/api/session/{}/interrupt", encode_segment(session_id));
        self.request_empty(reqwest::Method::POST, &path, &[], None)
            .await
    }

    /// Exporta la transferencia cruda de una sesión (`{info, messages}`). El
    /// saneado se hace en el dominio para no perder texto legible.
    pub async fn export_session(&self, session_id: &str) -> Result<Value, String> {
        let path = format!(
            "/api/experimental/session/{}/export",
            encode_segment(session_id)
        );
        let value = self
            .request_value(
                reqwest::Method::GET,
                &path,
                &[("sanitize", "false")],
                None,
            )
            .await?;
        Ok(data_value(value))
    }

    /// Adjunta o reemplaza una entrada de instrucciones de la sesión.
    pub async fn put_instruction_entry(
        &self,
        session_id: &str,
        key: &str,
        value: Value,
    ) -> Result<(), String> {
        let path = format!(
            "/api/experimental/session/{}/instructions/entries/{}",
            encode_segment(session_id),
            encode_segment(key)
        );
        self.request_empty(
            reqwest::Method::PUT,
            &path,
            &[],
            Some(serde_json::json!({ "value": value })),
        )
        .await
    }

    pub async fn delete_instruction_entry(&self, session_id: &str, key: &str) -> Result<(), String> {
        let path = format!(
            "/api/experimental/session/{}/instructions/entries/{}",
            encode_segment(session_id),
            encode_segment(key)
        );
        self.request_empty(reqwest::Method::DELETE, &path, &[], None)
            .await
    }

    async fn session_model_ref(&self, session_id: &str) -> Result<Option<ModelRef>, String> {
        let value = self
            .request_value(
                reqwest::Method::GET,
                &format!("/api/session/{}", encode_segment(session_id)),
                &[],
                None,
            )
            .await?;
        let data = value.get("data").unwrap_or(&value);
        Ok(data.get("model").and_then(model_ref_from_value))
    }

    async fn default_model_ref(&self) -> Result<Option<ModelRef>, String> {
        let value = self
            .request_value(reqwest::Method::GET, "/api/config", &[], None)
            .await?;
        let documents = value.as_array().cloned().unwrap_or_else(|| vec![value]);
        for document in &documents {
            let info = document.get("info").unwrap_or(document);
            if let Some(model) = info.get("model").and_then(model_ref_from_value) {
                return Ok(Some(model));
            }
        }
        Ok(None)
    }

    /// Fija la variante de razonamiento del modelo activo de la sesión.
    pub async fn set_session_variant(
        &self,
        session_id: &str,
        variant: Option<&str>,
    ) -> Result<(), String> {
        let model = match self.session_model_ref(session_id).await? {
            Some(model) => model,
            None => self
                .default_model_ref()
                .await?
                .ok_or_else(|| "No se pudo resolver el modelo de la sesión".to_string())?,
        };
        let mut body = serde_json::json!({
            "providerID": model.provider_id,
            "id": model.id,
        });
        if let Some(variant) = variant {
            body["variant"] = Value::String(variant.to_string());
        }
        self.request_empty(
            reqwest::Method::POST,
            &format!("/api/session/{}/model", encode_segment(session_id)),
            &[],
            Some(serde_json::json!({ "model": body })),
        )
        .await
    }

    pub async fn send_message(&self, session_id: &str, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("El mensaje está vacío.".into());
        }
        let path = format!("/api/session/{}/prompt", encode_segment(session_id));
        self.request_value(
            reqwest::Method::POST,
            &path,
            &[],
            Some(serde_json::json!({ "text": text })),
        )
        .await?;
        Ok(())
    }

    pub async fn list_permissions(
        &self,
        session_id: &str,
    ) -> Result<Vec<PermissionRequest>, String> {
        let path = format!("/api/session/{}/permission", encode_segment(session_id));
        let Some(value) = self
            .request_optional_value(reqwest::Method::GET, &path, &[])
            .await?
        else {
            return Ok(Vec::new());
        };
        let items = items_from(value, "permisos")?;
        Ok(items.iter().filter_map(parse_permission_request).collect())
    }

    pub async fn reply_permission(
        &self,
        session_id: &str,
        request_id: &str,
        decision: PermissionDecision,
        message: Option<&str>,
    ) -> Result<(), String> {
        let path = format!(
            "/api/session/{}/permission/{}/reply",
            encode_segment(session_id),
            encode_segment(request_id)
        );
        let decision = match decision {
            PermissionDecision::Once => "once",
            PermissionDecision::Always => "always",
            PermissionDecision::Reject => "reject",
        };
        let mut body = Map::new();
        body.insert("decision".to_string(), Value::String(decision.into()));
        if let Some(message) = message.map(str::trim).filter(|value| !value.is_empty()) {
            body.insert("message".to_string(), Value::String(message.to_string()));
        }
        self.request_empty(reqwest::Method::POST, &path, &[], Some(Value::Object(body)))
            .await
    }

    pub async fn list_forms(&self, session_id: &str) -> Result<Vec<AgentForm>, String> {
        let path = format!("/api/session/{}/form", encode_segment(session_id));
        let Some(value) = self
            .request_optional_value(reqwest::Method::GET, &path, &[])
            .await?
        else {
            return Ok(Vec::new());
        };
        let items = items_from(value, "formularios")?;
        Ok(items.iter().filter_map(parse_agent_form).collect())
    }

    pub async fn reply_form(
        &self,
        session_id: &str,
        form_id: &str,
        answer: &FormAnswer,
    ) -> Result<(), String> {
        let path = format!(
            "/api/session/{}/form/{}/reply",
            encode_segment(session_id),
            encode_segment(form_id)
        );
        let answer = serde_json::to_value(answer).map_err(|error| {
            format!("No se pudo serializar la respuesta del formulario: {error}")
        })?;
        self.request_empty(
            reqwest::Method::POST,
            &path,
            &[],
            Some(serde_json::json!({ "answer": answer })),
        )
        .await
    }

    pub async fn cancel_form(
        &self,
        session_id: &str,
        form_id: &str,
        message: Option<&str>,
    ) -> Result<(), String> {
        let path = format!(
            "/api/session/{}/form/{}",
            encode_segment(session_id),
            encode_segment(form_id)
        );
        let message = message.map(str::trim).filter(|value| !value.is_empty());
        let query: Vec<(&str, &str)> = message
            .map(|value| vec![("message", value)])
            .unwrap_or_default();
        self.request_empty(reqwest::Method::DELETE, &path, &query, None)
            .await
    }
}

/// Decodificador incremental de Server-Sent Events: acepta trozos arbitrarios
/// y separa eventos por línea en blanco, uniendo los campos `data:`.
#[derive(Debug, Default)]
pub struct SseDecoder {
    buffer: Vec<u8>,
}

impl SseDecoder {
    /// Añade bytes recibidos y devuelve los eventos completos ya parseados.
    pub fn push(&mut self, chunk: &[u8]) -> Result<Vec<ChatEvent>, String> {
        self.buffer.extend_from_slice(chunk);
        let mut out = Vec::new();
        while let Some((end, separator)) = find_event_boundary(&self.buffer) {
            let block: Vec<u8> = self.buffer.drain(..end).collect();
            self.buffer.drain(..separator.min(self.buffer.len()));
            if let Some(event) = parse_sse_block(&block)? {
                out.push(event);
            }
        }
        Ok(out)
    }

    /// Vacía el buffer al terminar la conexión: procesa un último evento sin
    /// separador final si lo hubiera.
    pub fn finish(&mut self) -> Result<Vec<ChatEvent>, String> {
        let mut out = Vec::new();
        if !self.buffer.is_empty() {
            let block = std::mem::take(&mut self.buffer);
            if let Some(event) = parse_sse_block(&block)? {
                out.push(event);
            }
        }
        Ok(out)
    }
}

/// Devuelve (fin del bloque, longitud del separador) del primer evento
/// completo. Acepta `\n\n`, `\r\n\r\n`, `\n\r\n` y `\r\n\n`.
fn find_event_boundary(buffer: &[u8]) -> Option<(usize, usize)> {
    let mut index = 0;
    while index < buffer.len() {
        if buffer[index] == b'\n' && index + 1 < buffer.len() && buffer[index + 1] == b'\n' {
            return Some((index, 2));
        }
        if buffer[index] == b'\n'
            && index + 2 < buffer.len()
            && buffer[index + 1] == b'\r'
            && buffer[index + 2] == b'\n'
        {
            return Some((index, 3));
        }
        if buffer[index] == b'\r'
            && index + 3 < buffer.len()
            && buffer[index + 1] == b'\n'
            && buffer[index + 2] == b'\r'
            && buffer[index + 3] == b'\n'
        {
            return Some((index, 4));
        }
        if buffer[index] == b'\r'
            && index + 2 < buffer.len()
            && buffer[index + 1] == b'\n'
            && buffer[index + 2] == b'\n'
        {
            return Some((index, 3));
        }
        index += 1;
    }
    None
}

fn parse_sse_block(block: &[u8]) -> Result<Option<ChatEvent>, String> {
    let text = String::from_utf8_lossy(block);
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut data_lines = Vec::new();
    for line in normalized.split('\n') {
        if let Some(rest) = line.strip_prefix("data:") {
            data_lines.push(rest.trim_start());
        }
    }
    if data_lines.is_empty() {
        return Ok(None);
    }
    let data = data_lines.join("\n");
    if data.trim().is_empty() {
        return Ok(None);
    }
    serde_json::from_str::<ChatEvent>(&data)
        .map(Some)
        .map_err(|error| format!("Evento SSE inválido del servidor opencode: {error}"))
}

/// Stream SSE ya conectado; `next_event` entrega los eventos conforme llegan.
pub struct EventStream {
    response: reqwest::Response,
    decoder: SseDecoder,
    pending: VecDeque<ChatEvent>,
    done: bool,
}

impl EventStream {
    pub async fn next_event(&mut self) -> Result<Option<ChatEvent>, String> {
        loop {
            if let Some(event) = self.pending.pop_front() {
                return Ok(Some(event));
            }
            if self.done {
                return Ok(None);
            }
            match self.response.chunk().await {
                Ok(Some(bytes)) => {
                    let events = self.decoder.push(&bytes)?;
                    self.pending.extend(events);
                }
                Ok(None) => {
                    self.done = true;
                    let events = self.decoder.finish()?;
                    self.pending.extend(events);
                }
                Err(error) => {
                    return Err(format!(
                        "Se perdió la conexión con el stream de eventos de opencode: {error}"
                    ));
                }
            }
        }
    }
}

fn encode_segment(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn parse_json_body(path: &str, text: &str) -> Result<Value, String> {
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(text)
        .map_err(|error| format!("Respuesta inválida del servidor opencode en {path}: {error}"))
}

fn http_error(path: &str, status: reqwest::StatusCode, body: &str) -> String {
    let detail = body.trim();
    if detail.is_empty() {
        format!("El servidor opencode respondió {status} en {path}")
    } else {
        let detail: String = detail.chars().take(200).collect();
        format!("El servidor opencode respondió {status} en {path}: {detail}")
    }
}

fn data_value(value: Value) -> Value {
    match value {
        Value::Object(mut map) => {
            if let Some(data) = map.remove("data") {
                data
            } else {
                Value::Object(map)
            }
        }
        other => other,
    }
}

fn items_from(value: Value, what: &str) -> Result<Vec<Value>, String> {
    match data_value(value) {
        Value::Array(items) => Ok(items),
        Value::Null => Ok(Vec::new()),
        _ => Err(format!(
            "Respuesta del servidor opencode sin lista de {what}"
        )),
    }
}

fn parse_raw_session(item: &Value) -> Option<RawSessionSummary> {
    let id = item.get("id")?.as_str()?.trim();
    if id.is_empty() {
        return None;
    }
    serde_json::from_value(item.clone()).ok()
}

fn parse_sessions(value: Value) -> Result<Vec<SessionSummary>, String> {
    let items = items_from(value, "sesiones")?;
    let raw = items
        .iter()
        .filter_map(parse_raw_session)
        .collect::<Vec<_>>();
    Ok(sort_sessions_by_recent(&to_session_summaries(&raw)))
}

fn model_ref_from_value(value: &Value) -> Option<ModelRef> {
    if let Some(text) = value.as_str() {
        return parse_model_ref(Some(text));
    }
    let object = value.as_object()?;
    let provider = object
        .get("providerID")
        .or_else(|| object.get("providerId"))?
        .as_str()?;
    let id = object
        .get("id")
        .or_else(|| object.get("model"))
        .or_else(|| object.get("modelID"))?
        .as_str()?;
    if provider.is_empty() || id.is_empty() {
        return None;
    }
    Some(ModelRef {
        provider_id: provider.to_string(),
        id: id.to_string(),
    })
}

fn parse_created_session(value: Value) -> Result<SessionSummary, String> {
    let value = data_value(value);
    let raw = parse_raw_session(&value)
        .ok_or_else(|| "El servidor opencode creó la sesión pero no devolvió su id".to_string())?;
    to_session_summaries(&[raw])
        .into_iter()
        .next()
        .ok_or_else(|| "El servidor opencode devolvió una sesión inválida".to_string())
}

fn parse_raw_message(item: &Value) -> Option<RawMessage> {
    let id = item.get("id")?.as_str()?.trim();
    if id.is_empty() {
        return None;
    }
    let mut value = item.clone();
    if let Some(object) = value.as_object_mut() {
        // Un modelo incompleto no debe tirar el mensaje entero.
        let model_valid = object
            .get("model")
            .and_then(Value::as_object)
            .is_some_and(|model| {
                model
                    .get("providerID")
                    .and_then(Value::as_str)
                    .is_some_and(|value| !value.is_empty())
                    && model
                        .get("id")
                        .and_then(Value::as_str)
                        .is_some_and(|value| !value.is_empty())
            });
        if !model_valid {
            object.remove("model");
        }
    }
    serde_json::from_value(value).ok()
}

fn text_field(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn texts_field(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_permission_request(value: &Value) -> Option<PermissionRequest> {
    let object = value.as_object()?;
    let id = text_field(value, "id")?;
    let session_id = text_field(value, "sessionID")?;
    let action = text_field(value, "action")?;
    let resources = texts_field(value, "resources");
    let save = texts_field(value, "save");
    let message = object
        .get("message")
        .and_then(Value::as_str)
        .map(str::to_string);
    let metadata = object
        .get("metadata")
        .filter(|value| value.is_object())
        .cloned();
    let source = object
        .get("source")
        .and_then(Value::as_object)
        .and_then(|source| {
            let kind = source.get("type")?.as_str()?.trim();
            let message_id = source.get("messageID")?.as_str()?.trim();
            let id = source.get("id")?.as_str()?.trim();
            if kind.is_empty() || message_id.is_empty() || id.is_empty() {
                return None;
            }
            Some(PermissionSource {
                kind: kind.to_string(),
                message_id: message_id.to_string(),
                id: id.to_string(),
            })
        });
    Some(PermissionRequest {
        id,
        session_id,
        action,
        resources,
        save: (!save.is_empty()).then_some(save),
        message,
        metadata,
        source,
    })
}

fn parse_form_options(value: Option<&Value>) -> Vec<FormOption> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let object = item.as_object()?;
                    let value = text_field(item, "value")?;
                    let label = text_field(item, "label")?;
                    let description = object
                        .get("description")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    Some(FormOption {
                        value,
                        label,
                        description,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_form_when(value: Option<&Value>) -> Vec<FormWhen> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let object = item.as_object()?;
                    let key = text_field(item, "key")?;
                    let op = match object.get("op")?.as_str()? {
                        "eq" => FormWhenOp::Eq,
                        "neq" => FormWhenOp::Neq,
                        _ => return None,
                    };
                    let condition = match object.get("value")? {
                        Value::String(value) => FormConditionValue::String(value.clone()),
                        Value::Number(value) => {
                            FormConditionValue::Number(value.as_f64().unwrap_or_default())
                        }
                        Value::Bool(value) => FormConditionValue::Bool(*value),
                        _ => return None,
                    };
                    Some(FormWhen {
                        key,
                        op,
                        value: condition,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_form_field(value: &Value) -> Option<FormField> {
    let object = value.as_object()?;
    let key = text_field(value, "key")?;
    let kind = text_field(value, "type")?;
    let title = object
        .get("title")
        .and_then(Value::as_str)
        .map(str::to_string);
    let description = object
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_string);
    let required = object
        .get("required")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let hidden = object
        .get("hidden")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let when = parse_form_when(object.get("when"));
    let count = |name: &str| {
        object
            .get(name)
            .and_then(Value::as_u64)
            .map(|value| value as usize)
    };
    let form_field_kind = match kind.as_str() {
        "string" => FormFieldKind::String {
            format: text_field(value, "format"),
            min_length: count("minLength"),
            max_length: count("maxLength"),
            pattern: text_field(value, "pattern"),
            placeholder: text_field(value, "placeholder"),
            options: parse_form_options(object.get("options")),
            default: string_default(object.get("default")),
            custom: object
                .get("custom")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        },
        "number" | "integer" => FormFieldKind::Number {
            integer: kind == "integer",
            minimum: object.get("minimum").and_then(Value::as_f64),
            maximum: object.get("maximum").and_then(Value::as_f64),
            default: object.get("default").and_then(Value::as_f64),
        },
        "boolean" => FormFieldKind::Boolean {
            default: object.get("default").and_then(Value::as_bool),
        },
        "multiselect" => FormFieldKind::Multiselect {
            options: parse_form_options(object.get("options")),
            min_items: count("minItems"),
            max_items: count("maxItems"),
            default: object
                .get("default")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                }),
            custom: object
                .get("custom")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        },
        "external" => FormFieldKind::External {
            url: text_field(value, "url")?,
        },
        _ => return None,
    };
    Some(FormField {
        key,
        title,
        description,
        required,
        hidden,
        when,
        kind: form_field_kind,
    })
}

fn string_default(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_string)
}

fn parse_agent_form(value: &Value) -> Option<AgentForm> {
    let object = value.as_object()?;
    let id = text_field(value, "id")?;
    let session_id = text_field(value, "sessionID")?;
    let title = text_field(value, "title").unwrap_or_else(|| "Pregunta del agente".to_string());
    let metadata = object
        .get("metadata")
        .filter(|value| value.is_object())
        .cloned();
    let fields = object
        .get("fields")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(parse_form_field).collect())
        .unwrap_or_default();
    Some(AgentForm {
        id,
        session_id,
        title,
        metadata,
        fields,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;

    #[derive(Debug, Clone)]
    struct RecordedRequest {
        method: String,
        path: String,
        authorization: Option<String>,
        body: String,
    }

    struct FakeServer {
        base_url: String,
        requests: Arc<Mutex<Vec<RecordedRequest>>>,
        stop: Arc<AtomicBool>,
        join: Option<thread::JoinHandle<()>>,
    }

    impl FakeServer {
        fn start<F>(handler: F) -> Self
        where
            F: Fn(&str, &str, &str) -> (u16, String) + Send + 'static,
        {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            listener.set_nonblocking(true).unwrap();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let requests_thread = Arc::clone(&requests);
            let stop_thread = Arc::clone(&stop);
            let join = thread::spawn(move || {
                while !stop_thread.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let Some(request) = read_request(&mut stream) else {
                                continue;
                            };
                            requests_thread.lock().unwrap().push(request.clone());
                            let (status, body) =
                                handler(&request.method, &request.path, &request.body);
                            let reason = match status {
                                200 => "OK",
                                204 => "No Content",
                                401 => "Unauthorized",
                                404 => "Not Found",
                                405 => "Method Not Allowed",
                                500 => "Internal Server Error",
                                _ => "Status",
                            };
                            let response = format!(
                                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                body.len(),
                                body
                            );
                            let _ = stream.write_all(response.as_bytes());
                            let _ = stream.flush();
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                base_url: format!("http://127.0.0.1:{port}"),
                requests,
                stop,
                join: Some(join),
            }
        }

        fn take_requests(&self) -> Vec<RecordedRequest> {
            std::mem::take(&mut *self.requests.lock().unwrap())
        }
    }

    impl Drop for FakeServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    fn read_request(stream: &mut std::net::TcpStream) -> Option<RecordedRequest> {
        stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
        let mut raw = Vec::new();
        let mut buffer = [0u8; 1024];
        loop {
            let read = stream.read(&mut buffer).ok()?;
            if read == 0 {
                break;
            }
            raw.extend_from_slice(&buffer[..read]);
            if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&raw[..position]).to_string();
                let content_length = head
                    .lines()
                    .find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        name.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().ok())?
                    })
                    .unwrap_or(0);
                let body_start = position + 4;
                while raw.len() < body_start + content_length {
                    let read = stream.read(&mut buffer).ok()?;
                    if read == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buffer[..read]);
                }
                let mut lines = head.lines();
                let request_line = lines.next()?;
                let mut parts = request_line.split_whitespace();
                let method = parts.next()?.to_string();
                let path = parts.next()?.to_string();
                let authorization = lines.find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("authorization")
                        .then(|| value.trim().to_string())
                });
                let body = String::from_utf8_lossy(
                    &raw[body_start..raw.len().min(body_start + content_length)],
                )
                .to_string();
                return Some(RecordedRequest {
                    method,
                    path,
                    authorization,
                    body,
                });
            }
        }
        None
    }

    fn client(server: &FakeServer) -> ChatClient {
        ChatClient::new(server.base_url.clone(), "secreto").unwrap()
    }

    #[tokio::test]
    async fn lista_sesiones_ordenadas_y_filtra_entradas_invalidas() {
        let server = FakeServer::start(|method, path, _| {
            assert_eq!(method, "GET");
            assert!(path.starts_with("/api/session?"));
            (
                200,
                serde_json::json!({
                    "data": [
                        { "id": "old", "title": "Vieja", "time": { "created": 1, "updated": 10 } },
                        { "id": "new", "title": "  Nueva  ", "time": { "created": 1, "updated": 30 },
                          "metadata": { "opentemplates.profile": { "id": "p", "name": "Perfil" } } },
                        { "title": "sin id" },
                        { "id": "  ", "title": "id vacío" }
                    ]
                })
                .to_string(),
            )
        });
        let sessions = client(&server).list_sessions("/tmp/demo").await.unwrap();
        assert_eq!(
            sessions.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            vec!["new", "old"]
        );
        assert_eq!(sessions[0].title, "Nueva");
        assert_eq!(sessions[0].profile.as_ref().unwrap().name, "Perfil");

        let requests = server.take_requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].authorization.as_deref(),
            Some("Basic b3BlbmNvZGU6c2VjcmV0bw==")
        );
        assert!(requests[0].path.contains("directory=%2Ftmp%2Fdemo"));
        assert!(requests[0].path.contains("limit=100"));
        assert!(requests[0].path.contains("archived=false"));
    }

    #[tokio::test]
    async fn crea_sesion_con_ubicacion_titulo_y_modelo() {
        let server = FakeServer::start(|method, path, body| {
            assert_eq!(method, "POST");
            assert_eq!(path, "/api/session");
            let payload: Value = serde_json::from_str(body).unwrap();
            assert_eq!(payload["location"]["directory"], "/tmp/demo");
            assert_eq!(payload["title"], "Chat · Demo");
            assert_eq!(payload["model"]["providerID"], "anthropic");
            assert_eq!(payload["model"]["id"], "claude");
            (
                200,
                serde_json::json!({
                    "data": {
                        "id": "s-new",
                        "title": "Chat · Demo",
                        "time": { "created": 100, "updated": 100 }
                    }
                })
                .to_string(),
            )
        });
        let session = client(&server)
            .create_session("/tmp/demo", "Chat · Demo", Some("anthropic/claude"))
            .await
            .unwrap();
        assert_eq!(session.id, "s-new");
        assert_eq!(session.title, "Chat · Demo");
    }

    #[tokio::test]
    async fn listar_mensajes_mapea_usuario_y_asistente() {
        let server = FakeServer::start(|method, path, _| {
            assert_eq!(method, "GET");
            assert!(path.starts_with("/api/session/s1/message?"));
            assert!(path.contains("limit=200"));
            assert!(path.contains("order=asc"));
            (
                200,
                serde_json::json!({
                    "data": [
                        { "id": "a1", "type": "assistant", "time": { "created": 200 },
                          "content": [{ "type": "text", "text": "respuesta" }],
                          "model": { "providerID": "anthropic", "id": "claude" } },
                        { "id": "u1", "type": "user", "text": "hola", "time": { "created": 100 } },
                        { "type": "user", "text": "sin id" },
                        { "id": "u2", "type": "user", "text": "modelo roto", "time": { "created": 300 },
                          "model": { "providerID": "anthropic" } }
                    ]
                })
                .to_string(),
            )
        });
        let messages = client(&server).list_messages("s1").await.unwrap();
        assert_eq!(
            messages.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["u1", "a1", "u2"]
        );
        assert_eq!(messages[0].text, "hola");
        assert_eq!(messages[1].text, "respuesta");
        assert_eq!(messages[1].model.as_ref().unwrap().id, "claude");
        assert!(messages[2].model.is_none());
    }

    #[tokio::test]
    async fn enviar_mensaje_envia_prompt_y_rechaza_vacio() {
        let server = FakeServer::start(|method, path, body| {
            assert_eq!(method, "POST");
            assert_eq!(path, "/api/session/s1/prompt");
            let payload: Value = serde_json::from_str(body).unwrap();
            assert_eq!(payload["text"], "hola mundo");
            (
                200,
                serde_json::json!({ "data": { "id": "i1", "type": "user" } }).to_string(),
            )
        });
        let client = client(&server);
        client.send_message("s1", "  hola mundo  ").await.unwrap();
        assert_eq!(server.take_requests().len(), 1);

        let error = client.send_message("s1", "   ").await.unwrap_err();
        assert!(error.contains("vacío"));
        assert!(server.take_requests().is_empty());
    }

    #[tokio::test]
    async fn permisos_y_formularios_se_listan_y_responden() {
        let server = FakeServer::start(|method, path, body| {
            match (method, path) {
            ("GET", "/api/session/s1/permission") => (
                200,
                serde_json::json!({
                    "data": [{
                        "id": "per_1",
                        "sessionID": "s1",
                        "action": "bash",
                        "resources": ["ls", "  "],
                        "save": ["ls"],
                        "message": "Listar archivos",
                        "source": { "type": "tool", "messageID": "m1", "id": "t1" }
                    }, { "id": "sin-sesion" }]
                })
                .to_string(),
            ),
            ("POST", "/api/session/s1/permission/per_1/reply") => {
                let payload: Value = serde_json::from_str(body).unwrap();
                assert_eq!(payload["decision"], "reject");
                assert_eq!(payload["message"], "mejor no");
                (204, String::new())
            }
            ("GET", "/api/session/s1/form") => (
                200,
                serde_json::json!({
                    "data": [{
                        "id": "frm_1",
                        "sessionID": "s1",
                        "title": "¿Qué entorno?",
                        "fields": [
                            {
                                "key": "entorno",
                                "type": "string",
                                "title": "Entorno",
                                "required": true,
                                "options": [{ "value": "dev", "label": "Desarrollo" }],
                                "default": "dev"
                            },
                            { "key": "otro", "type": "string", "when": [{ "key": "entorno", "op": "neq", "value": "dev" }] },
                            { "key": "roto", "type": "desconocido" }
                        ]
                    }]
                })
                .to_string(),
            ),
            ("POST", "/api/session/s1/form/frm_1/reply") => {
                let payload: Value = serde_json::from_str(body).unwrap();
                assert_eq!(payload["answer"]["entorno"], "prod");
                (204, String::new())
            }
            ("DELETE", "/api/session/s1/form/frm_1?message=cancelado") => (204, String::new()),
            _ => (404, String::new()),
        }
        });
        let client = client(&server);
        let permissions = client.list_permissions("s1").await.unwrap();
        assert_eq!(permissions.len(), 1);
        assert_eq!(permissions[0].id, "per_1");
        assert_eq!(permissions[0].resources, vec!["ls"]);
        assert_eq!(permissions[0].source.as_ref().unwrap().id, "t1");

        client
            .reply_permission("s1", "per_1", PermissionDecision::Reject, Some("mejor no"))
            .await
            .unwrap();

        let forms = client.list_forms("s1").await.unwrap();
        assert_eq!(forms.len(), 1);
        assert_eq!(forms[0].title, "¿Qué entorno?");
        assert_eq!(forms[0].fields.len(), 2);
        let mut answer = FormAnswer::new();
        answer.insert(
            "entorno".to_string(),
            crate::core::domain::chat::FormValue::String("prod".into()),
        );
        client.reply_form("s1", "frm_1", &answer).await.unwrap();
        client
            .cancel_form("s1", "frm_1", Some("cancelado"))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn interrumpe_turno_y_exporta_sesion() {
        let server = FakeServer::start(|method, path, _| match (method, path) {
            ("POST", "/api/session/s1/interrupt") => (200, "{}".to_string()),
            ("GET", "/api/experimental/session/s1/export?sanitize=false") => (
                200,
                serde_json::json!({
                    "data": {
                        "info": { "id": "s1", "title": "Demo" },
                        "messages": [{ "id": "m1", "type": "user", "text": "hola" }]
                    }
                })
                .to_string(),
            ),
            _ => (404, String::new()),
        });
        let client = client(&server);
        client.interrupt_session("s1").await.unwrap();
        let transfer = client.export_session("s1").await.unwrap();
        assert_eq!(transfer["info"]["id"], "s1");
        assert_eq!(transfer["messages"][0]["text"], "hola");
        let requests = server.take_requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, "POST");
        assert_eq!(requests[0].path, "/api/session/s1/interrupt");
        assert_eq!(requests[1].method, "GET");
        assert!(requests[1].path.contains("sanitize=false"));
    }

    #[tokio::test]
    async fn permisos_y_formularios_no_disponibles_devuelven_vacio() {
        let server = FakeServer::start(|_, _, _| (404, "{}".to_string()));
        let client = client(&server);
        assert!(client.list_permissions("s1").await.unwrap().is_empty());
        assert!(client.list_forms("s1").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn error_de_http_se_reporta_con_estado_y_ruta() {
        let server = FakeServer::start(|_, _, _| (401, "no autorizado".to_string()));
        let error = client(&server)
            .list_sessions("/tmp/demo")
            .await
            .unwrap_err();
        assert!(error.contains("401"));
        assert!(error.contains("/api/session"));
    }

    #[tokio::test]
    async fn error_de_conexion_se_reporta_sin_panico() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let client = ChatClient::new(format!("http://127.0.0.1:{port}"), "secreto").unwrap();
        let error = client.list_sessions("/tmp/demo").await.unwrap_err();
        assert!(error.contains("No se pudo conectar con el servidor opencode"));
    }

    struct SseFakeServer {
        base_url: String,
        stop: Arc<AtomicBool>,
        join: Option<thread::JoinHandle<()>>,
    }

    impl SseFakeServer {
        fn start(status_line: &'static str, content_type: &'static str, body: Vec<u8>) -> Self {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            listener.set_nonblocking(true).unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_thread = Arc::clone(&stop);
            let body = Arc::new(body);
            let join = thread::spawn(move || {
                while !stop_thread.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = read_request(&mut stream);
                            let head = format!(
                                "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(&body);
                            let _ = stream.flush();
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                base_url: format!("http://127.0.0.1:{port}"),
                stop,
                join: Some(join),
            }
        }
    }

    impl Drop for SseFakeServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    fn sse_body(events: &[Value]) -> Vec<u8> {
        let mut body = String::new();
        for event in events {
            body.push_str("event: message\n");
            body.push_str(&format!("data: {event}\n\n"));
        }
        body.into_bytes()
    }

    #[test]
    fn decoder_sse_acepta_trozos_crlf_comentarios_y_multiples_eventos() {
        let first = "{\"type\":\"session.text.delta\",\"data\":{\"sessionID\":\"s1\",\"delta\":\"hola\"}}";
        let second = "{\"type\":\"session.idle\",\"data\":{\"sessionID\":\"s1\"}}";
        let raw = format!(
            ": comentario\r\n\r\nevent: ignored\r\ndata: {first}\r\n\r\nid: 7\ndata: {second}\n\n"
        );
        let bytes = raw.as_bytes();
        let mut decoder = SseDecoder::default();
        let mut events = Vec::new();
        for chunk in bytes.chunks(7) {
            events.extend(decoder.push(chunk).unwrap());
        }
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].kind, "session.text.delta");
        assert_eq!(events[0].data["delta"], "hola");
        assert_eq!(events[1].kind, "session.idle");
        assert!(decoder.finish().unwrap().is_empty());
    }

    #[test]
    fn decoder_sse_une_varias_lineas_data_y_respeta_utf8_partido() {
        let payload = "{\"type\":\"session.text.delta\",\"data\":{\"delta\":\"añ 🦀\"}}";
        let raw = format!("data: {payload}\n\n");
        let mut decoder = SseDecoder::default();
        let mut events = Vec::new();
        for chunk in raw.as_bytes().chunks(1) {
            events.extend(decoder.push(chunk).unwrap());
        }
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data["delta"], "añ 🦀");

        // Varias líneas `data:` se unen con salto de línea (JSON con
        // espacios entre tokens es válido).
        let mut decoder = SseDecoder::default();
        let events = decoder
            .push(b"data: {\"type\":\"session.idle\",\ndata: \"data\":{\"sessionID\":\"s1\"}}\n\n")
            .unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, "session.idle");
        assert_eq!(events[0].data["sessionID"], "s1");
    }

    #[test]
    fn decoder_sse_error_json_y_fin_sin_separador() {
        let mut decoder = SseDecoder::default();
        let error = decoder.push(b"data: {no-json}\n\n").unwrap_err();
        assert!(error.contains("Evento SSE inválido"));

        let mut decoder = SseDecoder::default();
        assert!(decoder.push(b"data: {\"type\":\"vcs.branch.updated\"}").unwrap().is_empty());
        let events = decoder.finish().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, "vcs.branch.updated");
    }

    #[tokio::test]
    async fn event_stream_lee_eventos_sse_del_servidor() {
        let events = vec![
            serde_json::json!({
                "type": "session.text.started",
                "data": { "sessionID": "s1", "assistantMessageID": "m1" }
            }),
            serde_json::json!({
                "type": "session.text.delta",
                "data": { "sessionID": "s1", "assistantMessageID": "m1", "delta": "hola" }
            }),
        ];
        let server = SseFakeServer::start("200 OK", "text/event-stream", sse_body(&events));
        let client = ChatClient::new(server.base_url.clone(), "secreto").unwrap();
        let mut stream = client.event_stream().await.unwrap();
        let first = stream.next_event().await.unwrap().unwrap();
        assert_eq!(first.kind, "session.text.started");
        let second = stream.next_event().await.unwrap().unwrap();
        assert_eq!(second.kind, "session.text.delta");
        assert_eq!(second.data["delta"], "hola");
        assert!(stream.next_event().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn event_stream_rechaza_errores_y_content_type_incorrecto() {
        let server = SseFakeServer::start("401 Unauthorized", "text/event-stream", b"no".to_vec());
        let error = ChatClient::new(server.base_url.clone(), "secreto")
            .unwrap()
            .event_stream()
            .await
            .err()
            .unwrap();
        assert!(error.contains("401"));
        drop(server);

        let server = SseFakeServer::start("200 OK", "application/json", b"{}".to_vec());
        let error = ChatClient::new(server.base_url.clone(), "secreto")
            .unwrap()
            .event_stream()
            .await
            .err()
            .unwrap();
        assert!(error.contains("text/event-stream"));
    }
}
