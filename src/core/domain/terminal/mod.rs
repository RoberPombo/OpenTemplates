//! Estado puro del dock de terminal, portado de
//! `OpenConfApp/src/domain/terminal/terminals.ts`: pestañas por PTY y buffer de
//! reconexión.
//!
//! El protocolo del servidor identifica el flujo de salida con un cursor
//! absoluto en bytes (frame binario `0x00` + `{"cursor":N}`). El cliente guarda
//! el último cursor confirmado y los bytes recibidos desde entonces; al
//! reconectar pide `cursor = confirmado + recibidos`, de modo que el servidor
//! reenvía solo lo que falta y no se duplica el scroll. Si nunca hubo cursor se
//! pide el buffer completo y se descarta el local para no pintar dos veces.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalState {
    Creating,
    Connecting,
    Connected,
    Dropped,
    Exited,
}

impl TerminalState {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "creating" => Some(Self::Creating),
            "connecting" => Some(Self::Connecting),
            "connected" => Some(Self::Connected),
            "dropped" => Some(Self::Dropped),
            "exited" => Some(Self::Exited),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Creating => "creating",
            Self::Connecting => "connecting",
            Self::Connected => "connected",
            Self::Dropped => "dropped",
            Self::Exited => "exited",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalInfoStatus {
    Running,
    Exited,
}

impl TerminalInfoStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "running" => Some(Self::Running),
            "exited" => Some(Self::Exited),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Exited => "exited",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInfo {
    pub id: String,
    pub title: String,
    pub status: TerminalInfoStatus,
    pub cwd: String,
    pub pid: u32,
    #[serde(default)]
    pub exit_code: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalTab {
    pub id: String,
    pub title: String,
    pub state: TerminalState,
    #[serde(default)]
    pub exit_code: Option<i64>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalBuffer {
    pub text: String,
    /// Último cursor confirmado por el servidor, en bytes del flujo.
    pub cursor: Option<i64>,
    /// Bytes recibidos después de ese cursor.
    pub bytes_since_cursor: i64,
}

pub const TERMINAL_BUFFER_LIMIT: usize = 200_000;

pub fn empty_buffer() -> TerminalBuffer {
    TerminalBuffer {
        text: String::new(),
        cursor: None,
        bytes_since_cursor: 0,
    }
}

/// Añade salida al buffer y recorta por el principio cuando supera el límite.
/// El recorte busca un salto de línea para no partir una secuencia ANSI.
pub fn append_output(buffer: &TerminalBuffer, text: &str, bytes: i64) -> TerminalBuffer {
    append_output_limited(buffer, text, bytes, TERMINAL_BUFFER_LIMIT)
}

pub fn append_output_limited(
    buffer: &TerminalBuffer,
    text: &str,
    bytes: i64,
    limit: usize,
) -> TerminalBuffer {
    if text.is_empty() && bytes <= 0 {
        return buffer.clone();
    }
    let mut next = format!("{}{}", buffer.text, text);
    let chars: Vec<char> = next.chars().collect();
    if chars.len() > limit {
        let tail: String = chars[chars.len().saturating_sub(limit)..].iter().collect();
        let newline = tail.find('\n');
        next = match newline {
            Some(position) => {
                let rest = &tail[position + 1..];
                if !rest.is_empty() {
                    rest.to_string()
                } else {
                    tail
                }
            }
            None => tail,
        };
    }
    TerminalBuffer {
        text: next,
        cursor: buffer.cursor,
        bytes_since_cursor: buffer.bytes_since_cursor + bytes.max(0),
    }
}

/// El servidor confirmó el cursor absoluto del flujo.
pub fn acknowledge_cursor(buffer: &TerminalBuffer, cursor: i64) -> TerminalBuffer {
    if cursor < 0 {
        return buffer.clone();
    }
    TerminalBuffer {
        cursor: Some(cursor),
        bytes_since_cursor: 0,
        ..buffer.clone()
    }
}

/// Cursor inicial de una conexión sin offset pedido: el servidor envía su
/// posición (normalmente 0) y los bytes ya recibidos en esta conexión cuentan
/// desde ahí. No se resetean, o la reconexión repetiría ese primer tramo.
pub fn establish_cursor(buffer: &TerminalBuffer, cursor: i64) -> TerminalBuffer {
    if cursor < 0 {
        return buffer.clone();
    }
    TerminalBuffer {
        cursor: Some(cursor),
        ..buffer.clone()
    }
}

/// Offset absoluto desde el que pedir la salida que falta.
pub fn resume_offset(buffer: &TerminalBuffer) -> Option<i64> {
    buffer
        .cursor
        .map(|cursor| cursor + buffer.bytes_since_cursor)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconnectPlan {
    pub cursor: Option<i64>,
    pub text: String,
}

/// Prepara la reconexión: con cursor conocido se conserva el texto local y se
/// pide solo lo nuevo; sin cursor el servidor reenvía su buffer retenido y el
/// texto local se descarta para no duplicarlo.
pub fn prepare_reconnect(buffer: &TerminalBuffer) -> ReconnectPlan {
    let cursor = resume_offset(buffer);
    ReconnectPlan {
        cursor,
        text: if cursor.is_none() {
            String::new()
        } else {
            buffer.text.clone()
        },
    }
}

pub fn add_tab(tabs: &[TerminalTab], tab: TerminalTab) -> Vec<TerminalTab> {
    if tabs.iter().any(|item| item.id == tab.id) {
        return tabs.to_vec();
    }
    let mut next = tabs.to_vec();
    next.push(tab);
    next
}

pub fn remove_tab(tabs: &[TerminalTab], id: &str) -> Vec<TerminalTab> {
    tabs.iter()
        .filter(|tab| tab.id != id)
        .cloned()
        .collect()
}

/// Cambios parciales de una pestaña. `None` = campo ausente; `Some(None)` =
/// `null`; `Some(Some(..))` = valor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalTabPatch {
    pub state: Option<TerminalState>,
    pub exit_code: Option<Option<i64>>,
    pub error: Option<Option<String>>,
}

pub fn patch_tab(tabs: &[TerminalTab], id: &str, patch: &TerminalTabPatch) -> Vec<TerminalTab> {
    tabs.iter()
        .map(|tab| {
            if tab.id != id {
                return tab.clone();
            }
            let mut next = tab.clone();
            if let Some(state) = patch.state {
                next.state = state;
            }
            if let Some(exit_code) = &patch.exit_code {
                next.exit_code = exit_code.clone();
            }
            if let Some(error) = &patch.error {
                next.error = error.clone();
            }
            next
        })
        .collect()
}

/// Reconcilia las pestañas con `pty.list`. Las pestañas en creación se
/// conservan aunque el servidor aún no las liste. Las que ya no existen en el
/// servidor se descartan.
pub fn merge_terminal_list(tabs: &[TerminalTab], infos: &[TerminalInfo]) -> Vec<TerminalTab> {
    let mut local: HashMap<&str, &TerminalTab> = HashMap::new();
    for tab in tabs {
        local.insert(tab.id.as_str(), tab);
    }
    let merged: Vec<TerminalTab> = infos
        .iter()
        .map(|info| {
            let exited = info.status == TerminalInfoStatus::Exited;
            if let Some(previous) = local.get(info.id.as_str()) {
                TerminalTab {
                    title: if info.title.is_empty() {
                        previous.title.clone()
                    } else {
                        info.title.clone()
                    },
                    state: if exited {
                        TerminalState::Exited
                    } else {
                        previous.state
                    },
                    exit_code: info.exit_code.or(previous.exit_code),
                    ..(*previous).clone()
                }
            } else {
                TerminalTab {
                    id: info.id.clone(),
                    title: if info.title.is_empty() {
                        "Terminal".to_string()
                    } else {
                        info.title.clone()
                    },
                    state: if exited {
                        TerminalState::Exited
                    } else {
                        TerminalState::Dropped
                    },
                    exit_code: info.exit_code,
                    error: None,
                }
            }
        })
        .collect();
    let creating: Vec<TerminalTab> = tabs
        .iter()
        .filter(|tab| {
            tab.state == TerminalState::Creating
                && !merged.iter().any(|item| item.id == tab.id)
        })
        .cloned()
        .collect();
    let mut result = merged;
    result.extend(creating);
    result
}

/// Siguiente título libre a partir de los ya usados (`Terminal N`).
pub fn next_terminal_title(tabs: &[TerminalTab]) -> String {
    let mut max: u64 = 0;
    for tab in tabs {
        let trimmed = tab.title.trim();
        if let Some(digits) = trimmed.strip_prefix("Terminal ") {
            if !digits.is_empty() && digits.chars().all(|ch| ch.is_ascii_digit()) {
                if let Ok(number) = digits.parse::<u64>() {
                    max = max.max(number);
                }
            }
        }
    }
    format!("Terminal {}", max.saturating_add(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_tab(id: &str, title: &str, state: TerminalState) -> TerminalTab {
        TerminalTab {
            id: id.into(),
            title: title.into(),
            state,
            exit_code: None,
            error: None,
        }
    }

    fn info(id: &str, title: &str, status: TerminalInfoStatus) -> TerminalInfo {
        TerminalInfo {
            id: id.into(),
            title: title.into(),
            status,
            cwd: "/tmp/demo".into(),
            pid: 11,
            exit_code: None,
        }
    }

    #[test]
    fn acumula_salida_y_bytes_desde_el_ultimo_cursor() {
        let mut buffer = empty_buffer();
        buffer = append_output(&buffer, "hola\n", 5);
        buffer = append_output(&buffer, "mundo", 5);
        assert_eq!(buffer.text, "hola\nmundo");
        assert_eq!(buffer.cursor, None);
        assert_eq!(buffer.bytes_since_cursor, 10);
        assert_eq!(resume_offset(&buffer), None);

        buffer = acknowledge_cursor(&buffer, 120);
        assert_eq!(buffer.cursor, Some(120));
        assert_eq!(buffer.bytes_since_cursor, 0);
        assert_eq!(resume_offset(&buffer), Some(120));

        buffer = append_output(&buffer, "más\n", 4);
        assert_eq!(resume_offset(&buffer), Some(124));
    }

    #[test]
    fn sin_cursor_confirmado_reconexion_descarta_texto_local() {
        let mut buffer = append_output(&empty_buffer(), "viejo\n", 6);
        assert_eq!(
            prepare_reconnect(&buffer),
            ReconnectPlan {
                cursor: None,
                text: String::new(),
            }
        );

        buffer = acknowledge_cursor(&buffer, 40);
        buffer = append_output(&buffer, "nuevo\n", 6);
        assert_eq!(
            prepare_reconnect(&buffer),
            ReconnectPlan {
                cursor: Some(46),
                text: "viejo\nnuevo\n".into(),
            }
        );
    }

    #[test]
    fn cursor_inicial_conserva_bytes_ya_recibidos() {
        let mut buffer = append_output(&empty_buffer(), "prompt$ ", 8);
        buffer = establish_cursor(&buffer, 0);
        assert_eq!(buffer.cursor, Some(0));
        assert_eq!(buffer.bytes_since_cursor, 8);
        assert_eq!(resume_offset(&buffer), Some(8));

        buffer = acknowledge_cursor(&buffer, 120);
        assert_eq!(resume_offset(&buffer), Some(120));
    }

    #[test]
    fn recorta_por_limite_buscando_salto_de_linea() {
        let mut buffer = empty_buffer();
        buffer = append_output_limited(&buffer, "linea uno\nlinea dos\nlinea tres\n", 33, 24);
        assert!(!buffer.text.starts_with("linea uno"));
        assert!(buffer.text.ends_with("linea tres\n"));
        assert!(buffer.text.starts_with("linea dos"));
    }

    #[test]
    fn append_ignora_llamada_vacia_y_bytes_negativos() {
        let start = empty_buffer();
        assert_eq!(append_output(&start, "", 0), start);
        assert_eq!(append_output(&start, "", -5), start);
        let next = append_output(&start, "x", -5);
        assert_eq!(next.text, "x");
        assert_eq!(next.bytes_since_cursor, 0);
        // Sin salto de línea tras el corte, se queda la cola.
        let clipped = append_output_limited(&start, "abcdef", 6, 4);
        assert_eq!(clipped.text, "cdef");
        // Si el salto es el último carácter, no se descarta el salto.
        let last_newline = append_output_limited(&start, "abcdef\n", 7, 3);
        assert_eq!(last_newline.text, "ef\n");
    }

    #[test]
    fn ignora_cursores_invalidos() {
        let buffer = acknowledge_cursor(&empty_buffer(), -3);
        assert_eq!(buffer.cursor, None);
        let buffer = establish_cursor(&empty_buffer(), -1);
        assert_eq!(buffer.cursor, None);
    }

    #[test]
    fn alta_cambio_de_estado_y_cierre_conservan_orden() {
        let tabs = add_tab(&[], with_tab("a", "Terminal 1", TerminalState::Connected));
        let tabs = add_tab(&tabs, with_tab("b", "Terminal 2", TerminalState::Connected));
        let tabs = add_tab(&tabs, with_tab("a", "Duplicada", TerminalState::Connected));
        let ids: Vec<&str> = tabs.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);

        let tabs = patch_tab(
            &tabs,
            "b",
            &TerminalTabPatch {
                state: Some(TerminalState::Dropped),
                error: Some(Some("caída".into())),
                ..Default::default()
            },
        );
        assert_eq!(tabs[1].state, TerminalState::Dropped);
        assert_eq!(tabs[1].error.as_deref(), Some("caída"));
        assert_eq!(patch_tab(&tabs, "no-existe", &TerminalTabPatch::default()), tabs);
        let patched_clear = patch_tab(
            &tabs,
            "b",
            &TerminalTabPatch {
                error: Some(None),
                exit_code: Some(Some(3)),
                ..Default::default()
            },
        );
        assert_eq!(patched_clear[1].error, None);
        assert_eq!(patched_clear[1].exit_code, Some(3));
        let remaining_tabs = remove_tab(&tabs, "a");
        let remaining: Vec<&str> = remaining_tabs
            .iter()
            .map(|item| item.id.as_str())
            .collect();
        assert_eq!(remaining, ["b"]);
    }

    #[test]
    fn reconcilia_con_pty_list_sin_duplicar_ni_perder_creandose() {
        let tabs = vec![
            with_tab("a", "Terminal 1", TerminalState::Connected),
            TerminalTab {
                exit_code: Some(1),
                ..with_tab("b", "Terminal 2", TerminalState::Exited)
            },
            with_tab("c", "Terminal 3", TerminalState::Creating),
        ];
        let mut infos = vec![
            info("a", "Terminal 1 renombrada", TerminalInfoStatus::Running),
            info("b", "Terminal 2", TerminalInfoStatus::Exited),
            info("d", "Terminal 4", TerminalInfoStatus::Running),
        ];
        infos[1].exit_code = Some(2);
        let merged = merge_terminal_list(&tabs, &infos);
        let ids: Vec<&str> = merged.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "d", "c"]);
        assert_eq!(merged[0].state, TerminalState::Connected);
        assert_eq!(merged[0].title, "Terminal 1 renombrada");
        assert_eq!(merged[1].state, TerminalState::Exited);
        assert_eq!(merged[1].exit_code, Some(2));
        assert_eq!(merged[2].state, TerminalState::Dropped);
        assert_eq!(merged[2].title, "Terminal 4");

        // Sin título en el servidor conserva el anterior (o "Terminal").
        let empty = merge_terminal_list(
            &tabs,
            &[
                info("a", "", TerminalInfoStatus::Running),
                info("z", "", TerminalInfoStatus::Exited),
            ],
        );
        assert_eq!(empty[0].title, "Terminal 1");
        assert_eq!(empty[1].title, "Terminal");
        assert_eq!(empty[1].state, TerminalState::Exited);
    }

    #[test]
    fn numera_siguiente_terminal_a_partir_de_titulos() {
        assert_eq!(next_terminal_title(&[]), "Terminal 1");
        assert_eq!(
            next_terminal_title(&[
                with_tab("a", "Terminal 2", TerminalState::Connected),
                with_tab("b", "bash", TerminalState::Connected),
            ]),
            "Terminal 3"
        );
        assert_eq!(
            next_terminal_title(&[
                with_tab("a", "  Terminal 10  ", TerminalState::Connected),
                with_tab("b", "Terminal x", TerminalState::Connected),
                with_tab("c", "Terminal -3", TerminalState::Connected),
            ]),
            "Terminal 11"
        );
    }
}
