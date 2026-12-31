//! Exportación legible de una sesión a Markdown, portada de
//! `OpenConfApp/src/domain/chat/markdownExport.ts`.
//!
//! Lógica pura: recibe la transferencia que devuelve `session.export` (ya
//! saneada si el usuario pidió sanear) y pinta título, mensajes de usuario y
//! agente, razonamiento y llamadas a herramientas con su estado.
//!
//! Los mensajes de sistema, compactaciones y cambios de modelo/agente quedan
//! fuera: no forman parte de la conversación que se quiere leer o compartir.

use serde_json::{Map, Value};

fn record(value: Option<&Value>) -> Option<&Map<String, Value>> {
    value.and_then(Value::as_object)
}

fn text(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str)
}

fn list(value: Option<&Value>) -> &[Value] {
    value
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// Colapsa saltos y espacios para títulos y líneas de una sola tirada.
fn single_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Código inline con suficiente número de backticks como para no romperse.
fn inline_code(value: &str) -> String {
    let collapsed = single_line(value);
    let clean = if collapsed.is_empty() { "?" } else { &collapsed };
    let mut longest = 0usize;
    let mut current = 0usize;
    for ch in clean.chars() {
        if ch == '`' {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    let delimiter = "`".repeat(longest + 1);
    let pad = if clean.starts_with('`') || clean.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{delimiter}{pad}{clean}{pad}{delimiter}")
}

/// Cita en bloque: cada línea lleva `>` para conservar los saltos.
fn blockquote(value: &str) -> String {
    value
        .split('\n')
        .map(|line| {
            if line.is_empty() {
                ">".to_string()
            } else {
                format!("> {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn tool_detail(state: Option<&Map<String, Value>>) -> String {
    let Some(input) = state
        .and_then(|state| state.get("input"))
        .and_then(Value::as_object)
    else {
        return String::new();
    };
    let keys = [
        "command",
        "description",
        "filePath",
        "path",
        "pattern",
        "query",
        "url",
    ];
    let mut candidate = None;
    for key in keys {
        if let Some(value) = input.get(key)
            && !value.is_null()
        {
            candidate = Some(value);
            break;
        }
    }
    let Some(Value::String(candidate)) = candidate else {
        return String::new();
    };
    single_line(candidate).chars().take(160).collect()
}

fn attachment_names(message: &Map<String, Value>) -> Vec<String> {
    let mut names = Vec::new();
    for item in list(message.get("files")) {
        if let Some(name) = record(Some(item))
            .and_then(|item| item.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            names.push(name.to_string());
        }
    }
    names
}

fn user_section(message: &Map<String, Value>) -> Vec<String> {
    let body = text(message.get("text")).map(str::trim).unwrap_or("");
    let files = attachment_names(message);
    if body.is_empty() && files.is_empty() {
        return Vec::new();
    }
    let mut section = vec!["## Usuario".to_string()];
    if !body.is_empty() {
        section.push(body.to_string());
    }
    if !files.is_empty() {
        let names = files
            .iter()
            .map(|name| inline_code(name))
            .collect::<Vec<_>>()
            .join(", ");
        section.push(format!("_Adjuntos: {names}_"));
    }
    section
}

fn tool_section(part: &Map<String, Value>) -> String {
    let state = record(part.get("state"));
    let name = text(part.get("name")).unwrap_or("tool");
    let status = state
        .and_then(|state| text(state.get("status")))
        .unwrap_or("unknown");
    let detail = tool_detail(state);
    let heading = format!("### Herramienta: {} ({status})", inline_code(name));
    if detail.is_empty() {
        heading
    } else {
        format!("{heading}\n\nDetalle: {}", inline_code(&detail))
    }
}

fn assistant_section(message: &Map<String, Value>) -> Vec<String> {
    let mut sections: Vec<String> = Vec::new();
    for raw in list(message.get("content")) {
        let Some(part) = record(Some(raw)) else {
            continue;
        };
        match text(part.get("type")) {
            Some("text") => {
                let body = text(part.get("text")).map(str::trim).unwrap_or("");
                if !body.is_empty() {
                    sections.push(body.to_string());
                }
            }
            Some("reasoning") => {
                let value = text(part.get("text")).map(str::trim).unwrap_or("");
                if !value.is_empty() {
                    sections.push(format!("### Razonamiento\n\n{}", blockquote(value)));
                }
            }
            Some("tool") => sections.push(tool_section(part)),
            _ => {}
        }
    }
    if sections.is_empty() {
        return Vec::new();
    }
    let mut result = vec!["## Agente".to_string()];
    result.extend(sections);
    result
}

/// Convierte una transferencia de sesión en un documento Markdown legible.
pub fn session_to_markdown(transfer: &Value) -> String {
    let info = record(transfer.get("info"));
    let raw_title = info
        .and_then(|info| info.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let collapsed = single_line(raw_title);
    let title = if collapsed.is_empty() {
        "Sesión".to_string()
    } else {
        collapsed
    };
    let mut blocks = vec![format!("# {title}")];
    for message in list(transfer.get("messages")) {
        let Some(message) = message.as_object() else {
            continue;
        };
        match text(message.get("type")) {
            Some("user") => blocks.extend(user_section(message)),
            Some("assistant") => blocks.extend(assistant_section(message)),
            _ => {}
        }
    }
    format!("{}\n", blocks.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn make_transfer() -> Value {
        json!({
            "info": { "id": "ses_1", "title": "Refactor de login" },
            "messages": [
                { "id": "msg_1", "type": "user", "text": "hola" },
                {
                    "id": "msg_2",
                    "type": "assistant",
                    "content": [
                        { "type": "reasoning", "text": "lo pienso\nsegunda línea" },
                        {
                            "type": "tool",
                            "name": "read",
                            "state": { "status": "completed", "input": { "path": "src/a.ts" } }
                        },
                        { "type": "text", "text": "buenas" }
                    ]
                }
            ]
        })
    }

    #[test]
    fn pinta_titulo_usuario_y_agente_con_texto_razonamiento_y_herramientas() {
        assert_eq!(
            session_to_markdown(&make_transfer()),
            "# Refactor de login\n\n\
             ## Usuario\n\n\
             hola\n\n\
             ## Agente\n\n\
             ### Razonamiento\n\n\
             > lo pienso\n\
             > segunda línea\n\n\
             ### Herramienta: `read` (completed)\n\n\
             Detalle: `src/a.ts`\n\n\
             buenas\n"
        );
    }

    #[test]
    fn colapsa_el_titulo_escapa_backticks_y_lista_adjuntos() {
        let markdown = session_to_markdown(&json!({
            "info": { "id": "ses_1", "title": "  Plan\ncon salto  " },
            "messages": [
                {
                    "id": "msg_1",
                    "type": "user",
                    "text": "",
                    "files": [{ "name": "notas`raras.md" }, { "name": "foto.png" }]
                },
                {
                    "id": "msg_2",
                    "type": "assistant",
                    "content": [{ "type": "tool", "name": "a`b", "state": { "status": "error" } }]
                }
            ]
        }));
        assert!(markdown.contains("# Plan con salto\n"));
        assert!(markdown.contains("_Adjuntos: ``notas`raras.md``, `foto.png`_"));
        assert!(markdown.contains("### Herramienta: ``a`b`` (error)"));
    }

    #[test]
    fn sin_titulo_usa_sesion_e_ignora_mensajes_que_no_son_de_la_conversacion() {
        let markdown = session_to_markdown(&json!({
            "info": { "id": "ses_1" },
            "messages": [
                { "id": "msg_0", "type": "system", "text": "instrucciones internas" },
                { "id": "msg_1", "type": "model-switched", "model": { "id": "m", "providerID": "p" } },
                { "id": "msg_2", "type": "user", "text": "único" }
            ]
        }));
        assert_eq!(markdown, "# Sesión\n\n## Usuario\n\núnico\n");
    }

    #[test]
    fn respeta_el_texto_ya_saneado() {
        let markdown = session_to_markdown(&json!({
            "info": { "id": "ses_1", "title": "Privada" },
            "messages": [
                {
                    "id": "msg_1",
                    "type": "user",
                    "text": "Mira <ruta> y usa <credencial>"
                }
            ]
        }));
        assert!(!markdown.contains("/home/ana"));
        assert!(markdown.contains("<ruta>"));
        assert!(markdown.contains("<credencial>"));
    }

    #[test]
    fn herramienta_prioriza_detalle_y_limita_longitud() {
        let long = "a".repeat(200);
        let markdown = session_to_markdown(&json!({
            "info": { "id": "s", "title": "T" },
            "messages": [{
                "id": "m",
                "type": "assistant",
                "content": [{
                    "type": "tool",
                    "name": "bash",
                    "state": {
                        "status": "running",
                        "input": { "command": long, "description": "no" }
                    }
                }]
            }]
        }));
        assert!(markdown.contains(&format!("Detalle: `{}`", "a".repeat(160))));
        assert!(!markdown.contains("no`"));
    }

    #[test]
    fn ignora_partes_vacias_y_entradas_invalidas() {
        let markdown = session_to_markdown(&json!({
            "info": { "id": "s" },
            "messages": [
                null,
                { "id": "m0", "type": "user", "text": "   " },
                {
                    "id": "m1",
                    "type": "assistant",
                    "content": [
                        { "type": "text", "text": "  " },
                        { "type": "reasoning", "text": " " },
                        "no-es-objeto"
                    ]
                }
            ]
        }));
        assert_eq!(markdown, "# Sesión\n");
    }

    #[test]
    fn cita_lineas_vacias_y_adjuntos_sin_nombre() {
        let markdown = session_to_markdown(&json!({
            "info": { "id": "s", "title": "T" },
            "messages": [
                {
                    "id": "m1",
                    "type": "user",
                    "text": "hola",
                    "files": [{ "name": "  " }, { "name": "a.txt" }]
                },
                {
                    "id": "m2",
                    "type": "assistant",
                    "content": [{ "type": "reasoning", "text": "uno\n\ndos" }]
                }
            ]
        }));
        assert!(markdown.contains("_Adjuntos: `a.txt`_"));
        assert!(markdown.contains("> uno\n>\n> dos"));
    }
}
