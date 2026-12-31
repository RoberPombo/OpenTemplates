//! Mensajes enviados que el servidor aún no ha entregado al agente (inbox de
//! `session.inbox.*`), portado de `OpenConfApp/src/domain/chat/inbox.ts`.

use serde::{Deserialize, Serialize};

/// Forma en que el servidor entrega un mensaje pendiente (`delivery`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InboxDelivery {
    Steer,
    Queue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedMessage {
    pub id: String,
    pub text: String,
    pub delivery: InboxDelivery,
}

pub fn is_inbox_delivery(value: &str) -> bool {
    matches!(value, "steer" | "queue")
}

pub fn inbox_delivery_label(delivery: InboxDelivery) -> &'static str {
    match delivery {
        InboxDelivery::Steer => "Siguiente paso",
        InboxDelivery::Queue => "Tras la respuesta",
    }
}

/// Añade un pendiente o reemplaza el existente por id sin mutar la lista.
pub fn upsert_queued_message(
    messages: &[QueuedMessage],
    message: QueuedMessage,
) -> Vec<QueuedMessage> {
    let mut next = messages.to_vec();
    if let Some(index) = next.iter().position(|item| item.id == message.id) {
        next[index] = message;
    } else {
        next.push(message);
    }
    next
}

/// Quita un pendiente; devuelve la misma lista si no estaba.
pub fn remove_queued_message(messages: &[QueuedMessage], id: &str) -> Vec<QueuedMessage> {
    if !messages.iter().any(|item| item.id == id) {
        return messages.to_vec();
    }
    messages
        .iter()
        .filter(|item| item.id != id)
        .cloned()
        .collect()
}

/// Cambia la entrega de un pendiente sin tocar el resto; misma lista si no cambia.
pub fn set_queued_delivery(
    messages: &[QueuedMessage],
    id: &str,
    delivery: InboxDelivery,
) -> Vec<QueuedMessage> {
    let Some(index) = messages.iter().position(|item| item.id == id) else {
        return messages.to_vec();
    };
    if messages[index].delivery == delivery {
        return messages.to_vec();
    }
    let mut next = messages.to_vec();
    next[index].delivery = delivery;
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: &str, text: &str, delivery: InboxDelivery) -> QueuedMessage {
        QueuedMessage {
            id: id.into(),
            text: text.into(),
            delivery,
        }
    }

    #[test]
    fn reconoce_solo_las_entregas_validas() {
        assert!(is_inbox_delivery("steer"));
        assert!(is_inbox_delivery("queue"));
        assert!(!is_inbox_delivery("otra"));
        assert!(!is_inbox_delivery(""));
        assert_eq!(inbox_delivery_label(InboxDelivery::Steer), "Siguiente paso");
        assert_eq!(inbox_delivery_label(InboxDelivery::Queue), "Tras la respuesta");
    }

    #[test]
    fn anade_al_final_y_reemplaza_por_id_sin_mutar() {
        let first = message("m1", "hola", InboxDelivery::Steer);
        let second = message("m2", "hola", InboxDelivery::Queue);
        let input = vec![first.clone()];

        assert_eq!(
            upsert_queued_message(&input, second.clone()),
            vec![first.clone(), second]
        );
        assert_eq!(
            upsert_queued_message(&input, message("m1", "cambio", InboxDelivery::Steer)),
            vec![message("m1", "cambio", InboxDelivery::Steer)]
        );
        assert_eq!(input, vec![first]);
    }

    #[test]
    fn quitar_devuelve_igual_si_no_estaba() {
        let input = vec![message("m1", "hola", InboxDelivery::Steer)];
        assert_eq!(remove_queued_message(&input, "otro"), input);
        assert!(remove_queued_message(&input, "m1").is_empty());
    }

    #[test]
    fn cambiar_entrega_conserva_el_resto() {
        let input = vec![
            message("m1", "hola", InboxDelivery::Steer),
            message("m2", "hola", InboxDelivery::Steer),
        ];
        assert_eq!(set_queued_delivery(&input, "m1", InboxDelivery::Steer), input);
        assert_eq!(set_queued_delivery(&input, "otro", InboxDelivery::Queue), input);
        assert_eq!(
            set_queued_delivery(&input, "m1", InboxDelivery::Queue),
            vec![
                message("m1", "hola", InboxDelivery::Queue),
                message("m2", "hola", InboxDelivery::Steer),
            ]
        );
        assert_eq!(input[0].delivery, InboxDelivery::Steer);
    }
}
