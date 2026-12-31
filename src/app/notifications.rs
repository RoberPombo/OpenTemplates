//! Toasts in-app persistentes y aviso nativo opcional.
//!
//! Los toasts se muestran siempre (con acción de descartar) para que ningún fin
//! de tarea o error se pierda si el escritorio no acepta notificaciones. Si el
//! ajuste `notifications` está activo se intenta además lanzar una notificación
//! nativa con `notify-rust` (crate disponible offline); si falla, el toast y el
//! banner existente quedan como fallback.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

impl ToastKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ToastKind::Info => "info",
            ToastKind::Success => "success",
            ToastKind::Error => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub title: String,
    pub message: String,
}

/// Cola acotada de toasts persistentes. Los nuevos sustituyen a los más
/// antiguos cuando se alcanza el límite; cada toast se descarta por su id.
#[derive(Debug, Clone)]
pub struct NotificationQueue {
    next_id: u64,
    capacity: usize,
    toasts: Vec<Toast>,
}

impl Default for NotificationQueue {
    fn default() -> Self {
        Self::with_capacity(4)
    }
}

impl NotificationQueue {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            next_id: 1,
            capacity: capacity.max(1),
            toasts: Vec::new(),
        }
    }

    pub fn push(&mut self, kind: ToastKind, title: &str, message: &str) -> Toast {
        let title = title.trim();
        let title = if title.is_empty() {
            match kind {
                ToastKind::Error => "Error",
                ToastKind::Success => "Listo",
                ToastKind::Info => "Aviso",
            }
        } else {
            title
        };
        let message = message.trim();
        let message = if message.is_empty() {
            "Sin detalles."
        } else {
            message
        };
        let toast = Toast {
            id: self.next_id,
            kind,
            title: title.to_string(),
            message: message.to_string(),
        };
        self.next_id += 1;
        if self.toasts.len() >= self.capacity {
            self.toasts.remove(0);
        }
        self.toasts.push(toast.clone());
        toast
    }

    pub fn dismiss(&mut self, id: u64) -> bool {
        let before = self.toasts.len();
        self.toasts.retain(|toast| toast.id != id);
        self.toasts.len() != before
    }

    pub fn toasts(&self) -> &[Toast] {
        &self.toasts
    }

    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }
}

/// Intenta una notificación nativa del escritorio. Puede fallar si no hay
/// sesión D-Bus/servidor de notificaciones; el llamador ya muestra el toast.
pub fn send_native(title: &str, body: &str) -> Result<(), String> {
    notify_rust::Notification::new()
        .summary(title)
        .body(body)
        .appname("OpenTemplates")
        .show()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encola_y_descarta_por_id() {
        let mut queue = NotificationQueue::default();
        let first = queue.push(ToastKind::Info, "Workspace", "Arrancado");
        let second = queue.push(ToastKind::Success, "Commit", "Creado");
        assert_eq!(first.id, 1);
        assert_eq!(second.id, 2);
        assert_eq!(queue.toasts().len(), 2);

        assert!(queue.dismiss(first.id));
        assert!(!queue.dismiss(first.id));
        assert_eq!(queue.toasts(), &[second]);
    }

    #[test]
    fn limita_la_cola_soltando_los_mas_antiguos() {
        let mut queue = NotificationQueue::with_capacity(2);
        let a = queue.push(ToastKind::Info, "a", "1");
        let b = queue.push(ToastKind::Info, "b", "2");
        let c = queue.push(ToastKind::Info, "c", "3");
        assert_eq!(queue.toasts().len(), 2);
        assert_eq!(queue.toasts()[0], b);
        assert_eq!(queue.toasts()[1], c);
        assert!(!queue.dismiss(a.id));
    }

    #[test]
    fn normaliza_textos_vacios_y_tipos() {
        let mut queue = NotificationQueue::default();
        let toast = queue.push(ToastKind::Error, "  ", "  ");
        assert_eq!(toast.title, "Error");
        assert_eq!(toast.message, "Sin detalles.");
        assert_eq!(toast.kind.as_str(), "error");
        assert!(queue.push(ToastKind::Success, "", "").title == "Listo");
        assert!(queue.push(ToastKind::Info, "", "").title == "Aviso");
    }

    #[test]
    fn capacidad_minima_es_uno() {
        let mut queue = NotificationQueue::with_capacity(0);
        queue.push(ToastKind::Info, "uno", "1");
        queue.push(ToastKind::Info, "dos", "2");
        assert_eq!(queue.toasts().len(), 1);
        assert_eq!(queue.toasts()[0].title, "dos");
    }
}
