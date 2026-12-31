//! Rebobinado de conversación (`session.revert.*` de opencode 2.6),
//! portado de `OpenConfApp/src/domain/chat/revert.ts`.
//!
//! El servidor marca con `revert.messageID` el corte: los mensajes desde ese
//! mensaje (incluido) quedan fuera de la conversación activa hasta que se
//! confirma el revert con un envío o se restaura con `revert.clear`.

use super::messages::ChatMessage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevertInfo {
    pub message_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RevertedMessages {
    pub visible: Vec<ChatMessage>,
    pub reverted: Vec<ChatMessage>,
}

/// Separa los mensajes visibles de los rebobinados a partir del mensaje marcado.
/// Sin marcador o si el mensaje ya no está, devuelve la lista completa intacta.
pub fn split_reverted_messages(
    messages: &[ChatMessage],
    revert_message_id: Option<&str>,
) -> RevertedMessages {
    let marker = revert_message_id.filter(|id| !id.is_empty());
    let Some(marker) = marker else {
        return RevertedMessages {
            visible: messages.to_vec(),
            reverted: Vec::new(),
        };
    };
    let Some(index) = messages.iter().position(|message| message.id == marker) else {
        return RevertedMessages {
            visible: messages.to_vec(),
            reverted: Vec::new(),
        };
    };
    RevertedMessages {
        visible: messages[..index].to_vec(),
        reverted: messages[index..].to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::chat::messages::ChatRole;

    fn message(id: &str, role: ChatRole, text: &str) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            role,
            text: text.into(),
            reasoning: String::new(),
            tools: Vec::new(),
            model: None,
            agent: None,
            created: 1,
            completed: None,
        }
    }

    fn messages() -> Vec<ChatMessage> {
        vec![
            message("u1", ChatRole::User, "hola"),
            message("a1", ChatRole::Assistant, "respuesta"),
            message("u2", ChatRole::User, "otra"),
            message("a2", ChatRole::Assistant, "otra respuesta"),
        ]
    }

    #[test]
    fn sin_marcador_devuelve_la_misma_lista_y_nada_rebobinado() {
        let input = messages();
        let result = split_reverted_messages(&input, None);
        assert_eq!(result.visible, input);
        assert!(result.reverted.is_empty());
        let empty = split_reverted_messages(&input, Some(""));
        assert_eq!(empty.visible, input);
        assert!(empty.reverted.is_empty());
    }

    #[test]
    fn separa_desde_el_mensaje_marcado_inclusive() {
        let input = messages();
        let result = split_reverted_messages(&input, Some("u2"));
        assert_eq!(
            result.visible.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
            vec!["u1", "a1"]
        );
        assert_eq!(
            result.reverted.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
            vec!["u2", "a2"]
        );
    }

    #[test]
    fn si_el_mensaje_marcado_no_esta_no_oculta_nada() {
        let input = messages();
        let result = split_reverted_messages(&input, Some("desconocido"));
        assert_eq!(result.visible, input);
        assert!(result.reverted.is_empty());
    }

    #[test]
    fn el_primer_mensaje_marcado_deja_todo_rebobinado() {
        let input = messages();
        let result = split_reverted_messages(&input, Some("u1"));
        assert!(result.visible.is_empty());
        assert_eq!(result.reverted, input);
    }
}
