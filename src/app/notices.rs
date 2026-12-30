//! Reducción de avisos y errores que se muestran en el banner de la UI.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeEvent {
    /// Resultado de `library::bootstrap`: error global y avisos acumulados.
    Bootstrap {
        error: Option<String>,
        notices: Vec<String>,
    },
    /// Una acción asíncrona lanzada desde la UI terminó con error.
    ActionFailed(String),
    /// El usuario cierra el banner.
    Dismiss,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoticeState {
    current: Option<Notice>,
}

impl NoticeState {
    pub fn apply(&mut self, event: NoticeEvent) {
        match event {
            NoticeEvent::Bootstrap { error, notices } => {
                self.current = bootstrap_notice(error.as_deref(), &notices);
            }
            NoticeEvent::ActionFailed(message) => {
                let text = message.trim();
                let text = if text.is_empty() {
                    "La acción falló sin detalles."
                } else {
                    text
                };
                self.current = Some(Notice {
                    kind: NoticeKind::Error,
                    text: text.to_string(),
                });
            }
            NoticeEvent::Dismiss => self.current = None,
        }
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.current.as_ref()
    }

    pub fn is_visible(&self) -> bool {
        self.current.is_some()
    }

    pub fn is_error(&self) -> bool {
        matches!(
            self.current,
            Some(Notice {
                kind: NoticeKind::Error,
                ..
            })
        )
    }

    pub fn text(&self) -> &str {
        self.current
            .as_ref()
            .map(|notice| notice.text.as_str())
            .unwrap_or("")
    }
}

fn bootstrap_notice(error: Option<&str>, notices: &[String]) -> Option<Notice> {
    let error = error.map(str::trim).filter(|text| !text.is_empty());
    let mut lines = Vec::new();
    if let Some(error) = error {
        lines.push(error.to_string());
    }
    for notice in notices {
        let notice = notice.trim();
        if !notice.is_empty() {
            lines.push(notice.to_string());
        }
    }
    if lines.is_empty() {
        return None;
    }
    let kind = if error.is_some() {
        NoticeKind::Error
    } else {
        NoticeKind::Info
    };
    Some(Notice {
        kind,
        text: lines.join("\n"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapea_avisos_del_bootstrap_como_info() {
        let mut state = NoticeState::default();
        state.apply(NoticeEvent::Bootstrap {
            error: None,
            notices: vec![
                "Perfil de repo migrado.".into(),
                "  ".into(),
                " Subperfiles creados. ".into(),
            ],
        });

        assert!(state.is_visible());
        assert!(!state.is_error());
        assert_eq!(
            state.text(),
            "Perfil de repo migrado.\nSubperfiles creados."
        );
        assert_eq!(
            state.notice(),
            Some(&Notice {
                kind: NoticeKind::Info,
                text: "Perfil de repo migrado.\nSubperfiles creados.".into(),
            })
        );
    }

    #[test]
    fn prioriza_error_del_bootstrap_y_conserva_avisos() {
        let mut state = NoticeState::default();
        state.apply(NoticeEvent::Bootstrap {
            error: Some(" opencode no está instalado ".into()),
            notices: vec!["Aviso previo".into()],
        });

        assert!(state.is_error());
        assert_eq!(state.text(), "opencode no está instalado\nAviso previo");
    }

    #[test]
    fn bootstrap_sin_mensajes_no_muestra_banner() {
        let mut state = NoticeState::default();
        state.apply(NoticeEvent::Bootstrap {
            error: Some("   ".into()),
            notices: vec!["".into()],
        });
        assert!(!state.is_visible());
        assert_eq!(state.text(), "");
        assert!(!state.is_error());
    }

    #[test]
    fn error_de_accion_sustituye_al_aviso_y_se_puede_cerrar() {
        let mut state = NoticeState::default();
        state.apply(NoticeEvent::Bootstrap {
            error: None,
            notices: vec!["Aviso".into()],
        });
        state.apply(NoticeEvent::ActionFailed("  no se pudo guardar  ".into()));

        assert!(state.is_visible());
        assert!(state.is_error());
        assert_eq!(state.text(), "no se pudo guardar");

        state.apply(NoticeEvent::Dismiss);
        assert!(!state.is_visible());
        assert!(!state.is_error());
        assert_eq!(state.notice(), None);
    }

    #[test]
    fn error_de_accion_vacio_tiene_mensaje_generico() {
        let mut state = NoticeState::default();
        state.apply(NoticeEvent::ActionFailed("  ".into()));
        assert!(state.is_error());
        assert_eq!(state.text(), "La acción falló sin detalles.");
    }
}
