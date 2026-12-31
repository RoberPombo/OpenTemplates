//! Estado de los servidores MCP de un workspace, portado de
//! `OpenConfApp/src/domain/chat/mcp.ts`.
//!
//! La presentación decide etiqueta, tono y acciones a partir de estos tipos.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpState {
    Connected,
    Pending,
    Disabled,
    Failed,
    NeedsAuth,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerStatus {
    pub name: String,
    pub state: McpState,
    /// Error legible que reporta el servidor cuando falla o pide auth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum McpAction {
    Connect,
    Disconnect,
}

pub fn mcp_state_label(state: McpState) -> &'static str {
    match state {
        McpState::Connected => "conectado",
        McpState::Pending => "conectando",
        McpState::Disabled => "desconectado",
        McpState::Failed => "fallando",
        McpState::NeedsAuth => "requiere autorización",
        McpState::Unknown => "sin estado",
    }
}

pub fn mcp_state_tone(state: McpState) -> &'static str {
    match state {
        McpState::Connected => "ok",
        McpState::Pending => "warn",
        McpState::Failed | McpState::NeedsAuth => "bad",
        _ => "",
    }
}

/// Solo un servidor conectado puede desconectarse; el resto puede reintentar.
pub fn mcp_action(state: McpState) -> McpAction {
    match state {
        McpState::Connected | McpState::Pending => McpAction::Disconnect,
        _ => McpAction::Connect,
    }
}

static ANSI_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]").expect("patrón ANSI válido"));

/// Texto legible para la fila: quita secuencias ANSI, colapsa espacios y corta
/// los errores kilométricos. Devuelve `None` si no hay nada que mostrar.
pub fn readable_mcp_error(error: Option<&str>, max: usize) -> Option<String> {
    let error = error.filter(|error| !error.is_empty())?;
    let stripped = ANSI_PATTERN.replace_all(error, "");
    let plain = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.is_empty() {
        return None;
    }
    if plain.chars().count() <= max {
        return Some(plain);
    }
    let cut = max.saturating_sub(1);
    let prefix: String = plain.chars().take(cut).collect();
    Some(format!("{}…", prefix.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etiquetas_y_tonos_se_corresponden_con_el_estado() {
        assert_eq!(mcp_state_label(McpState::Connected), "conectado");
        assert_eq!(mcp_state_label(McpState::Failed), "fallando");
        assert_eq!(
            mcp_state_label(McpState::NeedsAuth),
            "requiere autorización"
        );
        assert_eq!(mcp_state_label(McpState::Disabled), "desconectado");
        assert_eq!(mcp_state_label(McpState::Pending), "conectando");
        assert_eq!(mcp_state_label(McpState::Unknown), "sin estado");
        assert_eq!(mcp_state_tone(McpState::Connected), "ok");
        assert_eq!(mcp_state_tone(McpState::Pending), "warn");
        assert_eq!(mcp_state_tone(McpState::Failed), "bad");
        assert_eq!(mcp_state_tone(McpState::NeedsAuth), "bad");
        assert_eq!(mcp_state_tone(McpState::Disabled), "");
        assert_eq!(mcp_state_tone(McpState::Unknown), "");
    }

    #[test]
    fn conectado_y_pendiente_se_desconectan_el_resto_reintenta() {
        assert_eq!(mcp_action(McpState::Connected), McpAction::Disconnect);
        assert_eq!(mcp_action(McpState::Pending), McpAction::Disconnect);
        assert_eq!(mcp_action(McpState::Failed), McpAction::Connect);
        assert_eq!(mcp_action(McpState::NeedsAuth), McpAction::Connect);
        assert_eq!(mcp_action(McpState::Disabled), McpAction::Connect);
        assert_eq!(mcp_action(McpState::Unknown), McpAction::Connect);
    }

    #[test]
    fn error_del_servidor_en_una_linea_legible() {
        assert_eq!(readable_mcp_error(None, 240), None);
        assert_eq!(readable_mcp_error(Some("   "), 240), None);
        assert_eq!(
            readable_mcp_error(
                Some("\u{1b}[31mConnection closed:\n  MCP server process exited\u{1b}[0m"),
                240
            ),
            Some("Connection closed: MCP server process exited".to_string())
        );
        let long = "x".repeat(400);
        let short = readable_mcp_error(Some(&long), 40).unwrap();
        assert_eq!(short.chars().count(), 40);
        assert!(short.ends_with('…'));
        assert_eq!(readable_mcp_error(Some("abc"), 1), Some("…".to_string()));
    }
}
