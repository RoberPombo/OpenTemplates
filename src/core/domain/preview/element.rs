//! Selector de elemento del preview (dominio puro, sin React ni Tauri),
//! portado de `OpenConfApp/src/domain/preview/element.ts`.
//!
//! El payload llega por `postMessage` desde un iframe **no confiable** y por un
//! script inyectado por el proxy; se trata como **dato**, nunca como
//! instrucción. Todo string se recorta y se limpia; no se vuelca DOM.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PREVIEW_ELEMENT_SOURCE: &str = "opentemplates-preview-selector";
pub const PREVIEW_ELEMENT_VERSION: u32 = 1;

pub const PREVIEW_STYLE_PROPS: [&str; 24] = [
    "display",
    "position",
    "top",
    "right",
    "bottom",
    "left",
    "width",
    "height",
    "margin",
    "padding",
    "color",
    "background-color",
    "font-family",
    "font-size",
    "font-weight",
    "line-height",
    "letter-spacing",
    "text-align",
    "border",
    "border-radius",
    "z-index",
    "overflow",
    "flex-direction",
    "gap",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewElementLimits {
    pub selector: usize,
    pub tag: usize,
    pub role: usize,
    pub name: usize,
    pub text: usize,
    pub url: usize,
    pub style: usize,
}

pub const PREVIEW_ELEMENT_LIMITS: PreviewElementLimits = PreviewElementLimits {
    selector: 300,
    tag: 40,
    role: 80,
    name: 160,
    text: 200,
    url: 300,
    style: 80,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewElementContext {
    pub tag: String,
    pub role: Option<String>,
    pub selector: String,
    pub name: Option<String>,
    pub text: String,
    /// Ruta + query + hash dentro del preview (origen original, no el proxy).
    pub url: String,
    pub rect: Option<PreviewRect>,
    pub computed_styles: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewSelectorMessageType {
    Ready,
    Element,
    Exit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSelectorMessage {
    pub source: String,
    pub version: u32,
    #[serde(rename = "type")]
    pub kind: PreviewSelectorMessageType,
    pub nonce: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<PreviewElementContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_url: Option<String>,
}

const PROXY_PATH_PREFIX: &[u8] = b"/__ot__/t/";

/// Quita el prefijo con token del proxy si el contenido lo filtra por error.
pub fn strip_preview_proxy_path(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.len() < PROXY_PATH_PREFIX.len()
        || !bytes[..PROXY_PATH_PREFIX.len()].eq_ignore_ascii_case(PROXY_PATH_PREFIX)
    {
        return value.to_string();
    }
    let start = PROXY_PATH_PREFIX.len();
    let Some(offset) = bytes[start..].iter().position(|byte| *byte == b'/') else {
        return value.to_string();
    };
    let slash = start + offset;
    if slash == start {
        // El token del proxy no puede estar vacío.
        return value.to_string();
    }
    value[slash..].to_string()
}

pub fn clip_element(value: &Value, max: usize) -> String {
    let raw = match value {
        Value::String(text) => text.as_str(),
        _ => "",
    };
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let code = ch as u32;
        if code <= 0x1f || code == 0x7f {
            cleaned.push(' ');
        } else {
            cleaned.push(ch);
        }
    }
    let clean = cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if clean.chars().count() <= max {
        return clean;
    }
    let prefix: String = clean.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", prefix.trim_end())
}

fn sanitize_tag(value: &Value) -> String {
    let tag = clip_element(value, PREVIEW_ELEMENT_LIMITS.tag).to_lowercase();
    let mut chars = tag.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return String::new(),
    }
    if chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-') {
        tag
    } else {
        String::new()
    }
}

fn sanitize_optional(value: &Value, max: usize) -> Option<String> {
    let cleaned = clip_element(value, max);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn round_coordinate(value: f64) -> Option<f64> {
    if !value.is_finite() {
        return None;
    }
    Some((value * 100.0).round() / 100.0)
}

fn coordinate(value: Option<&Value>) -> Option<f64> {
    value.and_then(Value::as_f64).and_then(round_coordinate)
}

fn sanitize_rect(value: &Value) -> Option<PreviewRect> {
    let rect = value.as_object()?;
    Some(PreviewRect {
        x: coordinate(rect.get("x"))?,
        y: coordinate(rect.get("y"))?,
        width: coordinate(rect.get("width"))?,
        height: coordinate(rect.get("height"))?,
    })
}

fn sanitize_styles(value: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(styles) = value.as_object() else {
        return out;
    };
    for (key, val) in styles {
        if !PREVIEW_STYLE_PROPS.contains(&key.as_str()) {
            continue;
        }
        let cleaned = clip_element(val, PREVIEW_ELEMENT_LIMITS.style);
        if !cleaned.is_empty() {
            out.insert(key.clone(), cleaned);
        }
    }
    out
}

/// Valida y sanea un `PreviewElementContext` no confiable. Devuelve `None` si
/// no hay etiqueta ni selector utilizable. Nunca lanza.
pub fn sanitize_preview_element(raw: &Value) -> Option<PreviewElementContext> {
    let input = raw.as_object()?;
    let tag = sanitize_tag(input.get("tag").unwrap_or(&Value::Null));
    let selector = clip_element(
        input.get("selector").unwrap_or(&Value::Null),
        PREVIEW_ELEMENT_LIMITS.selector,
    );
    if tag.is_empty() && selector.is_empty() {
        return None;
    }
    let computed = match input.get("computedStyles") {
        Some(value) if !value.is_null() => sanitize_styles(value),
        _ => sanitize_styles(input.get("computed_styles").unwrap_or(&Value::Null)),
    };
    Some(PreviewElementContext {
        tag,
        role: sanitize_optional(
            input.get("role").unwrap_or(&Value::Null),
            PREVIEW_ELEMENT_LIMITS.role,
        ),
        selector,
        name: sanitize_optional(
            input.get("name").unwrap_or(&Value::Null),
            PREVIEW_ELEMENT_LIMITS.name,
        ),
        text: clip_element(
            input.get("text").unwrap_or(&Value::Null),
            PREVIEW_ELEMENT_LIMITS.text,
        ),
        url: strip_preview_proxy_path(&clip_element(
            input.get("url").unwrap_or(&Value::Null),
            PREVIEW_ELEMENT_LIMITS.url,
        )),
        rect: sanitize_rect(input.get("rect").unwrap_or(&Value::Null)),
        computed_styles: computed,
    })
}

/// Valida la forma de un mensaje `postMessage`. Origen (`event.origin`),
/// `event.source` y `targetOrigin` se comprueban en la capa de presentación;
/// aquí se verifica esquema + `nonce` + `source` + `version`.
pub fn is_preview_selector_message(raw: &Value, expected_nonce: &str) -> bool {
    let Some(message) = raw.as_object() else {
        return false;
    };
    if message.get("source").and_then(Value::as_str) != Some(PREVIEW_ELEMENT_SOURCE) {
        return false;
    }
    if message.get("version").and_then(Value::as_f64) != Some(PREVIEW_ELEMENT_VERSION as f64) {
        return false;
    }
    if message.get("nonce").and_then(Value::as_str) != Some(expected_nonce) {
        return false;
    }
    matches!(
        message.get("type").and_then(Value::as_str),
        Some("ready" | "element" | "exit")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sanea_un_elemento_valido_y_recorta_longitudes() {
        let element = sanitize_preview_element(&json!({
            "tag": "BUTTON",
            "role": "button",
            "selector": "#save",
            "name": "Guardar",
            "text": "  Guardar   ahora  ",
            "url": "/app",
            "rect": { "x": 1.234, "y": 2, "width": 100, "height": 40 },
            "computedStyles": {
                "background-color": "rgb(0,0,0)",
                "color": "red",
                "not-a-prop": "x"
            }
        }))
        .unwrap();
        assert_eq!(element.tag, "button");
        assert_eq!(element.text, "Guardar ahora");
        let mut expected = BTreeMap::new();
        expected.insert("background-color".into(), "rgb(0,0,0)".into());
        expected.insert("color".into(), "red".into());
        assert_eq!(element.computed_styles, expected);
        assert_eq!(
            element.rect,
            Some(PreviewRect {
                x: 1.23,
                y: 2.0,
                width: 100.0,
                height: 40.0,
            })
        );
    }

    #[test]
    fn quita_el_prefijo_con_token_del_proxy_de_la_url() {
        assert_eq!(
            strip_preview_proxy_path("/__ot__/t/abc123/app?x=1"),
            "/app?x=1"
        );
        assert_eq!(strip_preview_proxy_path("/__ot__/t/abc123/"), "/");
        assert_eq!(strip_preview_proxy_path("/app"), "/app");
        assert_eq!(
            strip_preview_proxy_path("/__OT__/T/abc/app"),
            "/app"
        );
        assert_eq!(
            strip_preview_proxy_path("/__ot__/t//app"),
            "/__ot__/t//app"
        );
        let element = sanitize_preview_element(&json!({
            "tag": "p",
            "selector": "p",
            "url": "/__ot__/t/abc123/seccion"
        }))
        .unwrap();
        assert_eq!(element.url, "/seccion");
    }

    #[test]
    fn recorta_strings_enormes_y_quita_caracteres_de_control() {
        let element = sanitize_preview_element(&json!({
            "tag": "a",
            "selector": "x".repeat(5000),
            "name": "n".repeat(5000),
            "text": format!("{}\u{0000}\u{0001}", "t".repeat(5000)),
            "url": "u".repeat(5000)
        }))
        .unwrap();
        assert!(element.selector.chars().count() <= PREVIEW_ELEMENT_LIMITS.selector);
        assert!(
            element.name.as_ref().unwrap().chars().count()
                <= PREVIEW_ELEMENT_LIMITS.name
        );
        assert!(element.text.chars().count() <= PREVIEW_ELEMENT_LIMITS.text);
        assert!(!element.text.contains('\u{0000}'));
        assert!(element.url.chars().count() <= PREVIEW_ELEMENT_LIMITS.url);
    }

    #[test]
    fn rechaza_payloads_sin_etiqueta_ni_selector_y_nunca_lanza() {
        assert_eq!(sanitize_preview_element(&json!(null)), None);
        assert_eq!(sanitize_preview_element(&json!("x")), None);
        assert_eq!(sanitize_preview_element(&json!({})), None);
        assert_eq!(
            sanitize_preview_element(&json!({ "tag": "<script>", "selector": "" })),
            None
        );
        assert_eq!(sanitize_preview_element(&json!({ "tag": "1bad" })), None);
    }

    #[test]
    fn ignora_propiedades_de_estilo_desconocidas_y_no_recorre_prototipos() {
        let element = sanitize_preview_element(&json!({
            "tag": "div",
            "selector": "div",
            "computedStyles": {
                "color": "red",
                "__proto__": { "evil": 1 },
                "x-extra": "y"
            }
        }))
        .unwrap();
        let mut expected = BTreeMap::new();
        expected.insert("color".into(), "red".into());
        assert_eq!(element.computed_styles, expected);

        // También acepta el alias snake_case cuando computedStyles falta.
        let snake = sanitize_preview_element(&json!({
            "tag": "div",
            "computed_styles": { "color": "blue" }
        }))
        .unwrap();
        assert_eq!(
            snake.computed_styles.get("color").map(String::as_str),
            Some("blue")
        );
    }

    #[test]
    fn rect_con_numeros_no_finitos_se_descarta() {
        assert_eq!(round_coordinate(f64::NAN), None);
        assert_eq!(round_coordinate(f64::INFINITY), None);
        assert_eq!(round_coordinate(f64::NEG_INFINITY), None);
        let element = sanitize_preview_element(&json!({
            "tag": "div",
            "selector": "div",
            "rect": { "x": "NaN", "y": 1, "width": 1, "height": 1 }
        }))
        .unwrap();
        assert_eq!(element.rect, None);
    }

    #[test]
    fn acepta_mensajes_validos_del_script() {
        let valid = json!({
            "source": PREVIEW_ELEMENT_SOURCE,
            "version": PREVIEW_ELEMENT_VERSION,
            "type": "element",
            "nonce": "n"
        });
        assert!(is_preview_selector_message(&valid, "n"));
        for kind in ["ready", "element", "exit"] {
            let mut message = valid.clone();
            message["type"] = json!(kind);
            assert!(is_preview_selector_message(&message, "n"));
        }
    }

    #[test]
    fn rechaza_origen_de_source_version_nonce_tipo_o_forma_incorrectos() {
        let valid = json!({
            "source": PREVIEW_ELEMENT_SOURCE,
            "version": PREVIEW_ELEMENT_VERSION,
            "type": "element",
            "nonce": "n"
        });
        let mut wrong_source = valid.clone();
        wrong_source["source"] = json!("evil");
        assert!(!is_preview_selector_message(&wrong_source, "n"));

        let mut wrong_version = valid.clone();
        wrong_version["version"] = json!(2);
        assert!(!is_preview_selector_message(&wrong_version, "n"));

        let mut wrong_nonce = valid.clone();
        wrong_nonce["nonce"] = json!("otro");
        assert!(!is_preview_selector_message(&wrong_nonce, "n"));

        let mut wrong_type = valid.clone();
        wrong_type["type"] = json!("hack");
        assert!(!is_preview_selector_message(&wrong_type, "n"));

        assert!(!is_preview_selector_message(&json!(null), "n"));
        assert!(!is_preview_selector_message(&json!("x"), "n"));
    }
}
