//! Resumen legible de mensajes crudos del servidor, portado de
//! `OpenConfApp/src/domain/chat/summary.ts`.
//!
//! Toma el primer mensaje del asistente con texto y lo recorta. Lo comparten
//! la arena y las delegaciones.

use super::messages::RawSessionMessage;

/// Longitud máxima por defecto del resumen, en caracteres.
pub const DEFAULT_SUMMARY_MAX_LENGTH: usize = 240;

fn clean_text(text: &str) -> String {
    let without_trailing_spaces = text
        .split('\n')
        .map(|line| line.trim_end_matches([' ', '\t']))
        .collect::<Vec<_>>()
        .join("\n");
    without_trailing_spaces.trim().to_string()
}

/// Primer mensaje del asistente con texto, recortado a `max_length` con
/// puntos suspensivos. `None` si no hay ninguno con texto.
pub fn run_summary_from_messages(
    messages: &[RawSessionMessage],
    max_length: usize,
) -> Option<String> {
    for message in messages {
        if message.message.kind.as_deref() != Some("assistant") {
            continue;
        }
        let text = message
            .message
            .content
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter(|part| part.kind.as_deref() == Some("text"))
            .map(|part| part.text.as_deref().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n\n");
        let text = clean_text(&text);
        if text.is_empty() {
            continue;
        }
        if text.chars().count() > max_length {
            let cut = max_length.saturating_sub(1);
            let prefix: String = text.chars().take(cut).collect();
            return Some(format!("{}…", prefix.trim_end()));
        }
        return Some(text);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::chat::messages::{RawMessage, RawPart};
    use serde_json::json;

    fn message(value: serde_json::Value) -> RawSessionMessage {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn toma_el_primer_asistente_con_texto_y_limpia_espacios() {
        let messages = vec![
            message(json!({ "type": "user", "id": "u1", "text": "hola" })),
            message(json!({
                "type": "assistant",
                "id": "a1",
                "content": [
                    { "type": "reasoning", "text": "pensando" },
                    { "type": "text", "text": "  hecho  " }
                ]
            })),
        ];
        assert_eq!(
            run_summary_from_messages(&messages, DEFAULT_SUMMARY_MAX_LENGTH).as_deref(),
            Some("hecho")
        );
    }

    #[test]
    fn une_partes_de_texto_y_recorta_con_puntos_suspensivos() {
        let raw = RawSessionMessage {
            message: RawMessage {
                kind: Some("assistant".into()),
                content: Some(vec![
                    RawPart {
                        kind: Some("text".into()),
                        text: Some("uno  \nlinea".into()),
                        ..Default::default()
                    },
                    RawPart {
                        kind: Some("text".into()),
                        text: Some("dos".into()),
                        ..Default::default()
                    },
                ]),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            run_summary_from_messages(&[raw], DEFAULT_SUMMARY_MAX_LENGTH).as_deref(),
            Some("uno\nlinea\n\ndos")
        );

        let long = message(json!({
            "type": "assistant",
            "id": "a2",
            "content": [{ "type": "text", "text": "x".repeat(20) }]
        }));
        assert_eq!(
            run_summary_from_messages(&[long], 10).as_deref(),
            Some("xxxxxxxxx…")
        );
    }

    #[test]
    fn ignora_mensajes_sin_texto_y_devuelve_none_si_no_hay_asistente() {
        let messages = vec![
            message(json!({ "type": "user", "id": "u", "text": "solo" })),
            message(json!({
                "type": "assistant",
                "id": "a",
                "content": [{ "type": "reasoning", "text": "pensando" }]
            })),
            message(json!({
                "type": "assistant",
                "id": "b",
                "content": [{ "type": "text", "text": "   " }]
            })),
        ];
        assert_eq!(run_summary_from_messages(&messages, 240), None);
        assert_eq!(run_summary_from_messages(&[], 240), None);
    }
}
