//! Lógica pura del preview, portada de `OpenConfApp/src/domain/preview/preview.ts`.
//!
//! Normaliza lo que escribe el usuario (puerto, host o URL) y traduce el
//! resultado del sondeo a un estado legible. Sin Slint, sin Tauri y sin red.

use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::core::preview::PreviewProbe;

pub const DEFAULT_PREVIEW_URL: &str = "http://localhost:5173";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewStateView {
    pub status: String,
    pub message: String,
}

fn clip(value: &str, limit: usize) -> String {
    let clean = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= limit {
        return clean;
    }
    let mut clipped: String = clean.chars().take(limit.saturating_sub(1)).collect();
    clipped = clipped.trim_end().to_string();
    clipped.push('…');
    clipped
}

/// Acepta lo que la gente escribe de verdad: `5173`, `:5173`,
/// `localhost:5173`, `127.0.0.1:5173/app` o una URL completa http(s).
/// Devuelve la URL canónica o un error en español listo para mostrar.
pub fn normalize_preview_url(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("Escribe una URL o un puerto (por ejemplo 5173).".into());
    }

    let has_scheme = value.find("://").is_some_and(|index| {
        let scheme = &value[..index];
        scheme.chars().next().is_some_and(|ch| ch.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '.' | '-'))
    });

    let port_only = parse_port_only(value);
    let candidate = if has_scheme {
        value.to_string()
    } else if let Some((port, rest)) = port_only {
        if !(1..=65535).contains(&port) {
            return Err("El puerto debe estar entre 1 y 65535.".into());
        }
        format!("http://localhost:{port}{rest}")
    } else if let Some(rest) = value.strip_prefix("//") {
        format!("http://{rest}")
    } else {
        format!("http://{value}")
    };

    let url = Url::parse(&candidate)
        .map_err(|_| "La URL no es válida. Ejemplo: http://localhost:5173".to_string())?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err("Solo se admiten direcciones http:// o https://.".into());
    }
    let host = url.host_str().unwrap_or_default();
    if host.is_empty() {
        return Err("La URL no incluye un servidor.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("La URL no puede incluir usuario ni contraseña.".into());
    }
    let canonical = if url.path() == "/" && url.query().is_none() && url.fragment().is_none() {
        url.origin().ascii_serialization()
    } else {
        url.to_string()
    };
    Ok(canonical)
}

fn parse_port_only(value: &str) -> Option<(u32, &str)> {
    let rest = value.strip_prefix(':').unwrap_or(value);
    let digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 5 {
        return None;
    }
    let tail = &rest[digits.len()..];
    if tail.is_empty() || tail.starts_with('/') {
        let port = digits.parse::<u32>().ok()?;
        Some((port, tail))
    } else {
        None
    }
}

/// Traduce el sondeo a un estado legible: listo con su detalle o error concreto.
pub fn describe_preview_probe(probe: &PreviewProbe) -> PreviewStateView {
    if !probe.ok {
        let message = probe
            .error
            .as_deref()
            .map(str::trim)
            .filter(|error| !error.is_empty())
            .unwrap_or("No se pudo conectar con la aplicación.");
        return PreviewStateView {
            status: "error".into(),
            message: message.to_string(),
        };
    }
    if !probe.verified {
        return PreviewStateView {
            status: "ready".into(),
            message: "Conexión establecida (HTTPS sin verificar).".into(),
        };
    }
    let status = probe.status.unwrap_or(0);
    let title = probe
        .title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .map(|title| format!(" · «{}»", clip(title, 70)))
        .unwrap_or_default();
    PreviewStateView {
        status: "ready".into(),
        message: format!("HTTP {status}{title}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> PreviewProbe {
        PreviewProbe {
            ok: true,
            status: Some(200),
            title: Some("Mi app".into()),
            error: None,
            frame_blocked: false,
            verified: true,
        }
    }

    #[test]
    fn normaliza_puerto_suelto_y_host_sin_esquema() {
        assert_eq!(
            normalize_preview_url("5173").unwrap(),
            "http://localhost:5173"
        );
        assert_eq!(
            normalize_preview_url(":3000").unwrap(),
            "http://localhost:3000"
        );
        assert_eq!(
            normalize_preview_url("4173/ruta").unwrap(),
            "http://localhost:4173/ruta"
        );
        assert_eq!(
            normalize_preview_url("  localhost:5173/  ").unwrap(),
            "http://localhost:5173"
        );
        assert_eq!(
            normalize_preview_url("127.0.0.1:8080/app").unwrap(),
            "http://127.0.0.1:8080/app"
        );
    }

    #[test]
    fn respeta_esquema_ruta_y_query() {
        assert_eq!(
            normalize_preview_url(DEFAULT_PREVIEW_URL).unwrap(),
            "http://localhost:5173"
        );
        assert_eq!(
            normalize_preview_url("https://localhost:8443/x?a=1").unwrap(),
            "https://localhost:8443/x?a=1"
        );
    }

    #[test]
    fn rechaza_vacios_esquemas_credenciales_y_puertos() {
        assert!(normalize_preview_url("").unwrap_err().contains("URL o un puerto"));
        assert!(normalize_preview_url("ftp://localhost").unwrap_err().contains("http"));
        assert!(
            normalize_preview_url("http://usuario:clave@localhost:5173")
                .unwrap_err()
                .contains("usuario")
        );
        assert!(normalize_preview_url("70000").unwrap_err().contains("puerto"));
        assert!(normalize_preview_url("no es una url").is_err());
    }

    #[test]
    fn describe_sondeo_listo_https_y_error() {
        let view = describe_preview_probe(&ready());
        assert_eq!(view.status, "ready");
        assert_eq!(view.message, "HTTP 200 · «Mi app»");

        let mut unverified = ready();
        unverified.status = None;
        unverified.title = None;
        unverified.verified = false;
        let view = describe_preview_probe(&unverified);
        assert_eq!(view.status, "ready");
        assert_eq!(view.message, "Conexión establecida (HTTPS sin verificar).");

        let mut failed = ready();
        failed.ok = false;
        failed.status = None;
        failed.title = None;
        failed.error = Some("No hay nadie escuchando en localhost:5173.".into());
        let view = describe_preview_probe(&failed);
        assert_eq!(view.status, "error");
        assert_eq!(view.message, "No hay nadie escuchando en localhost:5173.");

        failed.error = None;
        assert!(describe_preview_probe(&failed).message.contains("No se pudo conectar"));
    }
}
