//! Avisos nativos del chat, portados de
//! `OpenConfApp/src/domain/chat/notifications.ts`.
//!
//! Lógica pura: qué evento merece una notificación, con qué texto y cuándo no
//! repetirla. El llamador aporta el foco, la hora y el último aviso.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationRequestRef {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(rename = "sessionID", default)]
    pub session_id: Option<String>,
}

/// Evento del servidor con los payloads ya estrechados que usan los avisos.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NotificationEvent {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub permission: Option<NotificationRequestRef>,
    #[serde(default)]
    pub form: Option<NotificationRequestRef>,
}

/// Motivo del aviso; decide el cuerpo y si entra en el throttling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationKind {
    TurnFinished,
    TurnFailed,
    TurnInterrupted,
    Approval,
    Question,
}

/// Aviso listo para el gateway, con el workspace y la sesión que lo provocan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPayload {
    pub kind: NotificationKind,
    pub workspace_id: String,
    pub session_id: String,
    pub title: String,
    pub body: String,
    /// Permiso o formulario que lo provoca, para no avisar dos veces del mismo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationWorkspace {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationContext {
    pub workspace: NotificationWorkspace,
    /// Título legible de la sesión del evento, si el llamador ya lo conoce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationState {
    pub enabled: bool,
    pub focused: bool,
    pub now: i64,
    /// Último aviso de turno de esa sesión, si lo hubo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_notified_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub throttle_ms: Option<i64>,
}

/// Tiempo mínimo entre avisos de turno de la misma sesión.
pub const NOTIFICATION_THROTTLE_MS: i64 = 10_000;

/// Valor persistido que activa la preferencia.
pub const NOTIFICATIONS_ON: &str = "1";

/// La preferencia solo está activa con el valor explícito; el resto es off.
pub fn notifications_enabled(value: Option<&str>) -> bool {
    value == Some(NOTIFICATIONS_ON)
}

fn text(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn trimmed_nonempty(value: &str) -> Option<&str> {
    let value = value.trim();
    if value.is_empty() { None } else { Some(value) }
}

/// Sesión a la que pertenece el evento. Permisos y formularios llegan anidados
/// en el evento estrechado; el resto trae `sessionID` en `data`.
pub fn event_session_id(event: &NotificationEvent) -> Option<String> {
    let permission = event
        .permission
        .as_ref()
        .and_then(|permission| permission.session_id.as_deref())
        .and_then(trimmed_nonempty);
    let form = event
        .form
        .as_ref()
        .and_then(|form| form.session_id.as_deref())
        .and_then(trimmed_nonempty);
    let data = event
        .data
        .as_ref()
        .and_then(Value::as_object)
        .and_then(|data| data.get("sessionID"))
        .and_then(|value| text(Some(value)));
    permission.or(form).or(data).map(str::to_string)
}

fn session_label(session_id: &str, session_title: Option<&str>) -> String {
    let title = session_title
        .map(str::trim)
        .filter(|title| !title.is_empty());
    match title {
        Some(title) => title.to_string(),
        None => format!("Sesión {}", session_id.chars().take(6).collect::<String>()),
    }
}

/// Solo los avisos de turno se agrupan; permisos y preguntas son bloqueantes.
pub fn is_throttled_kind(kind: NotificationKind) -> bool {
    matches!(
        kind,
        NotificationKind::TurnFinished
            | NotificationKind::TurnFailed
            | NotificationKind::TurnInterrupted
    )
}

/// Traduce un evento a un aviso, sin mirar preferencias ni foco. Devuelve None
/// para eventos que no cambian lo que el usuario tiene que mirar.
pub fn describe_notification(
    event: &NotificationEvent,
    context: &NotificationContext,
) -> Option<NotificationPayload> {
    let session_id = event_session_id(event)?;
    let title = format!(
        "{} · {}",
        context.workspace.name,
        session_label(&session_id, context.session_title.as_deref())
    );

    if event.permission.is_some() || event.kind == "permission.asked" {
        let request_id = event
            .permission
            .as_ref()
            .and_then(|permission| permission.id.as_deref())
            .filter(|id| !id.is_empty())
            .map(str::to_string);
        return Some(NotificationPayload {
            kind: NotificationKind::Approval,
            workspace_id: context.workspace.id.clone(),
            session_id,
            title,
            body: "Esperando tu aprobación".to_string(),
            request_id,
        });
    }

    if event.form.is_some() || event.kind == "form.created" {
        let request_id = event
            .form
            .as_ref()
            .and_then(|form| form.id.as_deref())
            .filter(|id| !id.is_empty())
            .map(str::to_string);
        return Some(NotificationPayload {
            kind: NotificationKind::Question,
            workspace_id: context.workspace.id.clone(),
            session_id,
            title,
            body: "El agente espera tu respuesta".to_string(),
            request_id,
        });
    }

    let (kind, body) = match event.kind.as_str() {
        "session.idle" | "session.execution.succeeded" => (
            NotificationKind::TurnFinished,
            "Turno terminado".to_string(),
        ),
        "session.execution.failed" => {
            let error = event
                .data
                .as_ref()
                .and_then(Value::as_object)
                .and_then(|data| data.get("error"))
                .and_then(Value::as_object)
                .and_then(|error| error.get("message"))
                .and_then(|value| text(Some(value)));
            let body = match error {
                Some(error) => format!("El turno falló: {error}"),
                None => "El turno falló".to_string(),
            };
            (NotificationKind::TurnFailed, body)
        }
        "session.execution.interrupted" => (
            NotificationKind::TurnInterrupted,
            "Turno interrumpido".to_string(),
        ),
        _ => return None,
    };

    Some(NotificationPayload {
        kind,
        workspace_id: context.workspace.id.clone(),
        session_id,
        title,
        body,
        request_id: None,
    })
}

/// Decide si toca avisar: preferencia activa, ventana sin foco y, en turnos
/// encadenados, al menos `throttleMs` desde el último aviso de la sesión.
pub fn decide_notification(
    event: &NotificationEvent,
    context: &NotificationContext,
    state: &NotificationState,
) -> Option<NotificationPayload> {
    let payload = describe_notification(event, context)?;
    if !state.enabled || state.focused {
        return None;
    }
    if is_throttled_kind(payload.kind) {
        let throttle = state.throttle_ms.unwrap_or(NOTIFICATION_THROTTLE_MS);
        if let Some(last_notified_at) = state.last_notified_at
            && state.now - last_notified_at < throttle
        {
            return None;
        }
    }
    Some(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(value: Value) -> NotificationEvent {
        serde_json::from_value(value).unwrap()
    }

    fn idle(data: Value) -> NotificationEvent {
        event(json!({ "type": "session.idle", "data": data }))
    }

    fn context() -> NotificationContext {
        NotificationContext {
            workspace: NotificationWorkspace {
                id: "w1".into(),
                name: "Demo".into(),
            },
            session_title: Some("Diseño de API".into()),
        }
    }

    fn workspace_only() -> NotificationContext {
        NotificationContext {
            workspace: NotificationWorkspace {
                id: "w1".into(),
                name: "Demo".into(),
            },
            session_title: None,
        }
    }

    fn enabled_state() -> NotificationState {
        NotificationState {
            enabled: true,
            focused: false,
            now: 1_000_000,
            last_notified_at: None,
            throttle_ms: None,
        }
    }

    #[test]
    fn solo_el_valor_explicito_activa_la_preferencia() {
        assert!(notifications_enabled(Some(NOTIFICATIONS_ON)));
        assert!(!notifications_enabled(Some("0")));
        assert!(!notifications_enabled(None));
        assert!(!notifications_enabled(Some("")));
    }

    #[test]
    fn lee_sesion_del_payload_y_de_eventos_estrechados() {
        assert_eq!(
            event_session_id(&event(json!({
                "type": "session.idle",
                "data": { "sessionID": "s1" }
            }))),
            Some("s1".to_string())
        );
        assert_eq!(
            event_session_id(&event(json!({
                "type": "permission.asked",
                "permission": { "id": "p1", "sessionID": "s2" }
            }))),
            Some("s2".to_string())
        );
        assert_eq!(
            event_session_id(&event(json!({
                "type": "form.created",
                "form": { "id": "f1", "sessionID": "s3" }
            }))),
            Some("s3".to_string())
        );
        assert_eq!(
            event_session_id(&event(json!({ "type": "session.idle", "data": {} }))),
            None
        );
        assert_eq!(
            event_session_id(&event(json!({ "type": "session.idle", "data": "basura" }))),
            None
        );
    }

    #[test]
    fn describe_turno_terminado_con_titulo_de_workspace_y_sesion() {
        assert_eq!(
            describe_notification(&idle(json!({ "sessionID": "s1" })), &context()),
            Some(NotificationPayload {
                kind: NotificationKind::TurnFinished,
                workspace_id: "w1".into(),
                session_id: "s1".into(),
                title: "Demo · Diseño de API".into(),
                body: "Turno terminado".into(),
                request_id: None,
            })
        );
    }

    #[test]
    fn sin_titulo_de_sesion_cae_a_identificador_corto() {
        assert_eq!(
            describe_notification(&idle(json!({ "sessionID": "s1" })), &workspace_only())
                .unwrap()
                .title,
            "Demo · Sesión s1"
        );
        assert_eq!(
            describe_notification(
                &idle(json!({ "sessionID": "abcdef123456" })),
                &workspace_only()
            )
            .unwrap()
            .title,
            "Demo · Sesión abcdef"
        );
    }

    #[test]
    fn succeeded_e_interrupted_tambien_cierran_el_turno() {
        let succeeded = describe_notification(
            &event(json!({
                "type": "session.execution.succeeded",
                "data": { "sessionID": "s1" }
            })),
            &context(),
        )
        .unwrap();
        assert_eq!(succeeded.kind, NotificationKind::TurnFinished);
        assert_eq!(succeeded.body, "Turno terminado");

        let interrupted = describe_notification(
            &event(json!({
                "type": "session.execution.interrupted",
                "data": { "sessionID": "s1" }
            })),
            &context(),
        )
        .unwrap();
        assert_eq!(interrupted.kind, NotificationKind::TurnInterrupted);
        assert_eq!(interrupted.body, "Turno interrumpido");
    }

    #[test]
    fn execution_failed_incluye_mensaje_de_error() {
        let payload = describe_notification(
            &event(json!({
                "type": "session.execution.failed",
                "data": { "sessionID": "s1", "error": { "message": "boom" } }
            })),
            &context(),
        )
        .unwrap();
        assert_eq!(payload.kind, NotificationKind::TurnFailed);
        assert_eq!(payload.body, "El turno falló: boom");

        let without_error = describe_notification(
            &event(json!({
                "type": "session.execution.failed",
                "data": { "sessionID": "s1" }
            })),
            &context(),
        )
        .unwrap();
        assert_eq!(without_error.body, "El turno falló");
    }

    #[test]
    fn permiso_y_pregunta_tienen_cuerpos_y_request_id() {
        let approval = describe_notification(
            &event(json!({
                "type": "permission.asked",
                "data": { "sessionID": "s1" },
                "permission": { "id": "per_1", "sessionID": "s1" }
            })),
            &context(),
        )
        .unwrap();
        assert_eq!(approval.kind, NotificationKind::Approval);
        assert_eq!(approval.body, "Esperando tu aprobación");
        assert_eq!(approval.request_id.as_deref(), Some("per_1"));

        let question = describe_notification(
            &event(json!({
                "type": "form.created",
                "data": { "sessionID": "s1" },
                "form": { "id": "frm_1", "sessionID": "s1" }
            })),
            &context(),
        )
        .unwrap();
        assert_eq!(question.kind, NotificationKind::Question);
        assert_eq!(question.body, "El agente espera tu respuesta");
        assert_eq!(question.request_id.as_deref(), Some("frm_1"));
    }

    #[test]
    fn permission_asked_sin_payload_estrechado_sigue_avisando() {
        let payload = describe_notification(
            &event(json!({
                "type": "permission.asked",
                "data": { "sessionID": "s1" }
            })),
            &context(),
        )
        .unwrap();
        assert_eq!(payload.kind, NotificationKind::Approval);
        assert!(payload.request_id.is_none());
    }

    #[test]
    fn eventos_sin_sesion_o_sin_interes_no_generan_aviso() {
        assert!(
            describe_notification(
                &event(json!({ "type": "session.idle", "data": {} })),
                &context()
            )
            .is_none()
        );
        assert!(
            describe_notification(
                &event(json!({
                    "type": "session.text.delta",
                    "data": { "sessionID": "s1" }
                })),
                &context()
            )
            .is_none()
        );
        assert!(
            describe_notification(
                &event(json!({
                    "type": "vcs.branch.updated",
                    "data": { "sessionID": "s1" }
                })),
                &context()
            )
            .is_none()
        );
    }

    #[test]
    fn decide_avisa_con_preferencia_activa_y_sin_foco() {
        assert_eq!(
            decide_notification(
                &idle(json!({ "sessionID": "s1" })),
                &context(),
                &enabled_state()
            )
            .unwrap()
            .kind,
            NotificationKind::TurnFinished
        );
        let mut disabled = enabled_state();
        disabled.enabled = false;
        assert!(
            decide_notification(&idle(json!({ "sessionID": "s1" })), &context(), &disabled)
                .is_none()
        );
        let mut focused = enabled_state();
        focused.focused = true;
        assert!(
            decide_notification(&idle(json!({ "sessionID": "s1" })), &context(), &focused)
                .is_none()
        );
    }

    #[test]
    fn throttling_no_repite_turno_antes_del_margen() {
        let now = enabled_state().now;
        let mut just_before = enabled_state();
        just_before.last_notified_at = Some(now - (NOTIFICATION_THROTTLE_MS - 1));
        assert!(
            decide_notification(
                &idle(json!({ "sessionID": "s1" })),
                &context(),
                &just_before
            )
            .is_none()
        );

        let mut at_margin = enabled_state();
        at_margin.last_notified_at = Some(now - NOTIFICATION_THROTTLE_MS);
        assert!(
            decide_notification(&idle(json!({ "sessionID": "s1" })), &context(), &at_margin)
                .is_some()
        );

        let mut zero_throttle = enabled_state();
        zero_throttle.throttle_ms = Some(0);
        zero_throttle.last_notified_at = Some(now);
        assert!(
            decide_notification(
                &idle(json!({ "sessionID": "s1" })),
                &context(),
                &zero_throttle
            )
            .is_some()
        );
    }

    #[test]
    fn permisos_y_preguntas_no_entran_en_throttling() {
        let permission = event(json!({
            "type": "permission.asked",
            "data": { "sessionID": "s1" },
            "permission": { "id": "per_1", "sessionID": "s1" }
        }));
        let mut state = enabled_state();
        state.last_notified_at = Some(state.now);
        let payload = decide_notification(&permission, &context(), &state).unwrap();
        assert_eq!(payload.kind, NotificationKind::Approval);
    }

    #[test]
    fn is_throttled_kind_solo_agrupa_cierres_de_turno() {
        assert!(is_throttled_kind(NotificationKind::TurnFinished));
        assert!(is_throttled_kind(NotificationKind::TurnFailed));
        assert!(is_throttled_kind(NotificationKind::TurnInterrupted));
        assert!(!is_throttled_kind(NotificationKind::Approval));
        assert!(!is_throttled_kind(NotificationKind::Question));
    }
}
