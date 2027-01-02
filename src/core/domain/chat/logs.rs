//! Líneas legibles del stream `experimental.session.log`, portadas de
//! `OpenConfApp/src/domain/chat/logs.ts`.
//!
//! Clasificación por nivel, ring buffer con tope y formato de hora local.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionLogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionLogLine {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub level: SessionLogLevel,
    pub message: String,
    /// Marca de tiempo en ms; `None` si el evento no la trae (`log.synced`).
    #[serde(default)]
    pub at: Option<f64>,
    /// Secuencia durable, usada como cursor `after` al reconectar.
    #[serde(default)]
    pub seq: Option<i64>,
}

/// Tope de líneas en memoria por sesión para que el buffer no crezca sin fin.
pub const SESSION_LOG_LIMIT: usize = 500;

/// Nivel legible a partir del tipo de evento y de si trae error.
pub fn session_log_level(kind: &str, has_error: bool) -> SessionLogLevel {
    if kind == "session.retry.scheduled" || kind.ends_with(".interrupted") {
        return SessionLogLevel::Warn;
    }
    if has_error || kind.ends_with(".failed") || kind.contains(".error") {
        return SessionLogLevel::Error;
    }
    if kind == "log.synced" || kind == "session.viewed" {
        return SessionLogLevel::Debug;
    }
    SessionLogLevel::Info
}

/// Añade una línea al final y conserva solo las `limit` más recientes.
pub fn append_session_log(
    lines: &[SessionLogLine],
    line: SessionLogLine,
    limit: usize,
) -> Vec<SessionLogLine> {
    if limit == 0 {
        return Vec::new();
    }
    let mut next = Vec::with_capacity(lines.len() + 1);
    next.extend_from_slice(lines);
    next.push(line);
    if next.len() > limit {
        next.drain(0..next.len() - limit);
    }
    next
}

/// Última secuencia conocida del buffer, para pedir `after` al reconectar.
pub fn last_session_log_seq(lines: &[SessionLogLine]) -> Option<i64> {
    lines.iter().rev().find_map(|line| line.seq)
}

/// Hora local HH:MM:SS para la línea; `--:--:--` si no hay tiempo válido.
pub fn format_session_log_time(at: Option<f64>) -> String {
    let Some(at) = at.filter(|value| value.is_finite()) else {
        return "--:--:--".to_string();
    };
    let Ok(timestamp) = Timestamp::from_millisecond(at as i64) else {
        return "--:--:--".to_string();
    };
    let zoned = timestamp.to_zoned_datetime(TimeZone::system());
    format!(
        "{:02}:{:02}:{:02}",
        zoned.hour(),
        zoned.minute(),
        zoned.second()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, seq: Option<i64>) -> SessionLogLine {
        SessionLogLine {
            id: id.to_string(),
            kind: "session.execution.started".to_string(),
            level: SessionLogLevel::Info,
            message: id.to_string(),
            at: None,
            seq,
        }
    }

    #[test]
    fn clasifica_errores_avisos_depuracion_e_info() {
        assert_eq!(
            session_log_level("session.step.failed", false),
            SessionLogLevel::Error
        );
        assert_eq!(
            session_log_level("session.tool.failed", false),
            SessionLogLevel::Error
        );
        assert_eq!(
            session_log_level("session.execution.started", true),
            SessionLogLevel::Error
        );
        assert_eq!(
            session_log_level("session.retry.scheduled", false),
            SessionLogLevel::Warn
        );
        assert_eq!(
            session_log_level("session.execution.interrupted", false),
            SessionLogLevel::Warn
        );
        assert_eq!(
            session_log_level("log.synced", false),
            SessionLogLevel::Debug
        );
        assert_eq!(
            session_log_level("session.viewed", false),
            SessionLogLevel::Debug
        );
        assert_eq!(
            session_log_level("session.execution.started", false),
            SessionLogLevel::Info
        );
        assert_eq!(
            session_log_level("evento.desconocido", false),
            SessionLogLevel::Info
        );
        assert_eq!(
            session_log_level("session.error.detail", false),
            SessionLogLevel::Error
        );
    }

    #[test]
    fn append_conserva_orden_y_recorta_por_el_principio() {
        let mut lines = Vec::new();
        for index in 0..SESSION_LOG_LIMIT + 2 {
            lines = append_session_log(&lines, line(&format!("l{index}"), None), SESSION_LOG_LIMIT);
        }
        assert_eq!(lines.len(), SESSION_LOG_LIMIT);
        assert_eq!(lines[0].id, "l2");
        assert_eq!(
            lines[lines.len() - 1].id,
            format!("l{}", SESSION_LOG_LIMIT + 1)
        );
    }

    #[test]
    fn append_respeta_tope_personalizado_y_cero() {
        let mut lines = Vec::new();
        lines = append_session_log(&lines, line("a", None), 2);
        lines = append_session_log(&lines, line("b", None), 2);
        lines = append_session_log(&lines, line("c", None), 2);
        let ids: Vec<_> = lines.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, vec!["b", "c"]);
        assert!(append_session_log(&lines, line("d", None), 0).is_empty());
    }

    #[test]
    fn last_seq_devuelve_la_ultima_no_nula() {
        assert_eq!(last_session_log_seq(&[]), None);
        assert_eq!(
            last_session_log_seq(&[line("a", Some(4)), line("b", None), line("c", Some(9))]),
            Some(9)
        );
        assert_eq!(
            last_session_log_seq(&[line("a", None), line("b", None)]),
            None
        );
    }

    #[test]
    fn formatea_hora_local_y_degrada_sin_tiempo_valido() {
        let at = jiff::civil::DateTime::new(2026, 12, 24, 9, 5, 7, 0)
            .unwrap()
            .to_zoned_datetime(TimeZone::system())
            .unwrap()
            .timestamp()
            .as_millisecond() as f64;
        assert_eq!(format_session_log_time(Some(at)), "09:05:07");
        assert_eq!(format_session_log_time(None), "--:--:--");
        assert_eq!(format_session_log_time(Some(f64::NAN)), "--:--:--");
    }
}
