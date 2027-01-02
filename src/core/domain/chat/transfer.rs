//! Exportar, importar y duplicar sesiones, portado de
//! `OpenConfApp/src/domain/chat/transfer.ts`.
//!
//! El fichero es un sobre con versión propia alrededor del `{info, messages}`
//! que devuelve y acepta `session.export/import` de opencode. El saneado es
//! propio: sustituye rutas personales y credenciales por marcadores.

use std::sync::LazyLock;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::core::domain::shared::{error_text, slugify};

/// Marca que identifica un fichero de sesión de OpenTemplates.
pub const SESSION_FILE_FORMAT: &str = "opentemplates.session";
/// Versión del formato que entiende esta build.
pub const SESSION_FILE_VERSION: i64 = 1;
/// Sustituto de una ruta absoluta del usuario en un export saneado.
pub const REDACTED_PATH: &str = "<ruta>";
/// Sustituto de una credencial en un export saneado.
pub const REDACTED_SECRET: &str = "<credencial>";
/// Título de reserva cuando el original no es utilizable.
pub const IMPORTED_TITLE: &str = "Sesión importada";

/// Formatos de exportación disponibles en la UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionExportFormat {
    Json,
    Markdown,
}

/// Fichero en disco: sobre versionado alrededor de la transferencia.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionFile {
    pub format: String,
    pub version: i64,
    pub exported_at: String,
    pub sanitized: bool,
    pub session: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryLocation {
    pub directory: String,
}

/// Payload listo para `session.import`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportPayload {
    pub info: Value,
    pub messages: Vec<Value>,
    pub location: DirectoryLocation,
}

static SECRET_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"sk-[A-Za-z0-9_-]{16,}",
        r"gh[pousr]_[A-Za-z0-9]{20,}",
        r"github_pat_[A-Za-z0-9_]{20,}",
        r"AKIA[0-9A-Z]{16}",
    ]
    .into_iter()
    .map(|pattern| Regex::new(pattern).expect("patrón de secreto válido"))
    .collect()
});

/// `\b(?:Bearer|Basic)\s+...` sin lookahead: se valida el token en el closure.
static BEARER_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:Bearer|Basic)\s+([A-Za-z0-9._~+/=-]{8,})").expect("patrón de Bearer válido")
});

/// Claves cuyo valor es una credencial completa.
static SECRET_KEYS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:authorization|api[-_]?key|access[-_]?token|refresh[-_]?token|token|password|secret|client[-_]?secret)$",
    )
    .expect("patrón de claves secretas válido")
});

/// Rutas absolutas de un directorio personal (`/home/ana/...`, `C:\Users\...`).
static USER_PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?:\/home\/[^\s"'`<>),;]+|\/Users\/[^\s"'`<>),;]+|\/root(?:\/[^\s"'`<>),;]*)?|[A-Za-z]:\\Users\\[^\s"'`<>),;]+)"#,
    )
    .expect("patrón de rutas personales válido")
});

/// Título que el sanitize del servidor sustituye por un marcador.
const SERVER_REDACTED_TITLE: &str = "[redacted:session-title:";

fn replace_bearer(text: &str) -> String {
    BEARER_PATTERN
        .replace_all(text, |caps: &Captures<'_>| {
            let token = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            let whole = caps.get(0).map(|m| m.as_str()).unwrap_or("");
            if token.bytes().any(|b| !b.is_ascii_alphabetic()) {
                REDACTED_SECRET.to_string()
            } else {
                whole.to_string()
            }
        })
        .into_owned()
}

fn scrub_text(value: &str) -> String {
    let mut result = value.to_string();
    for pattern in SECRET_PATTERNS.iter() {
        result = pattern.replace_all(&result, REDACTED_SECRET).into_owned();
    }
    result = replace_bearer(&result);
    USER_PATH.replace_all(&result, REDACTED_PATH).into_owned()
}

fn scrub_value(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(scrub_text(text)),
        Value::Array(items) => Value::Array(items.iter().map(scrub_value).collect()),
        Value::Object(object) => {
            let mut result = Map::new();
            for (key, inner) in object {
                if SECRET_KEYS.is_match(key) {
                    result.insert(key.clone(), Value::String(REDACTED_SECRET.to_string()));
                } else {
                    result.insert(key.clone(), scrub_value(inner));
                }
            }
            Value::Object(result)
        }
        other => other.clone(),
    }
}

/// Copia la transferencia sustituyendo rutas personales y credenciales por
/// marcadores. La ruta del workspace se sustituye siempre, aunque no sea del
/// home: el import la reemplaza por la del workspace de destino.
pub fn sanitize_transfer(transfer: &Value) -> Value {
    let mut info = transfer
        .get("info")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    info.insert(
        "location".to_string(),
        json!({ "directory": REDACTED_PATH }),
    );
    let info = scrub_value(&Value::Object(info));
    let messages = transfer
        .get("messages")
        .and_then(Value::as_array)
        .map(|messages| messages.iter().map(scrub_value).collect::<Vec<_>>())
        .unwrap_or_default();
    json!({ "info": info, "messages": messages })
}

fn iso_timestamp(ms: i64) -> String {
    Timestamp::from_millisecond(ms)
        .map(|timestamp| {
            timestamp
                .to_zoned_datetime(TimeZone::UTC)
                .strftime("%Y-%m-%dT%H:%M:%S%.3fZ")
                .to_string()
        })
        .unwrap_or_default()
}

/// Sobre versionado listo para serializar; no toca la transferencia recibida.
pub fn create_session_file(transfer: &Value, sanitized: bool, now_ms: i64) -> SessionFile {
    SessionFile {
        format: SESSION_FILE_FORMAT.to_string(),
        version: SESSION_FILE_VERSION,
        exported_at: iso_timestamp(now_ms),
        sanitized,
        session: transfer.clone(),
    }
}

/// JSON legible (dos espacios) con salto final, el formato que se escribe.
pub fn serialize_session_file(file: &SessionFile) -> String {
    let mut contents = serde_json::to_string_pretty(file).unwrap_or_else(|_| "{}".to_string());
    contents.push('\n');
    contents
}

fn corrupt_message(position: usize) -> String {
    format!("El archivo contiene un mensaje corrupto en la posición {position}.")
}

fn integer_version(value: &Value) -> Option<i64> {
    let number = value.as_number()?;
    if let Some(integer) = number.as_i64() {
        return Some(integer);
    }
    if let Some(integer) = number.as_u64() {
        return i64::try_from(integer).ok();
    }
    let float = number.as_f64()?;
    if float.is_finite()
        && float.fract() == 0.0
        && float >= i64::MIN as f64
        && float <= i64::MAX as f64
    {
        Some(float as i64)
    } else {
        None
    }
}

/// Valida y normaliza un fichero de sesión leído de disco.
pub fn parse_session_file(contents: &str) -> Result<SessionFile, String> {
    let value: Value =
        serde_json::from_str(contents).map_err(|_| "El archivo no es JSON válido.".to_string())?;
    let Some(root) = value.as_object() else {
        return Err("El archivo no es una sesión de OpenTemplates.".to_string());
    };
    if root.get("format").and_then(Value::as_str) != Some(SESSION_FILE_FORMAT) {
        return Err("El archivo no es una sesión de OpenTemplates.".to_string());
    }
    let Some(version) = root.get("version").and_then(integer_version) else {
        return Err("El archivo no indica una versión válida.".to_string());
    };
    if version != SESSION_FILE_VERSION {
        return Err(format!(
            "La versión del archivo ({version}) no es compatible; esta app admite la {SESSION_FILE_VERSION}."
        ));
    }
    let exported_at = root
        .get("exportedAt")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "El archivo no indica cuándo se exportó.".to_string())?;
    let sanitized = root
        .get("sanitized")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let session = root.get("session").and_then(Value::as_object);
    let info = session
        .and_then(|session| session.get("info"))
        .and_then(Value::as_object);
    let id = info
        .and_then(|info| info.get("id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty());
    let (Some(session), Some(info), Some(id)) = (session, info, id) else {
        return Err("La sesión del archivo no tiene identificador.".to_string());
    };
    if let Some(title) = info.get("title")
        && !title.is_string()
    {
        return Err("El título de la sesión del archivo no es válido.".to_string());
    }
    let Some(raw_messages) = session.get("messages").and_then(Value::as_array) else {
        return Err("El archivo no contiene la lista de mensajes de la sesión.".to_string());
    };
    let mut messages = Vec::with_capacity(raw_messages.len());
    for (index, item) in raw_messages.iter().enumerate() {
        let valid = item.as_object().is_some_and(|message| {
            message
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| !id.is_empty())
                && message
                    .get("type")
                    .and_then(Value::as_str)
                    .is_some_and(|kind| !kind.is_empty())
        });
        if !valid {
            return Err(corrupt_message(index + 1));
        }
        messages.push(item.clone());
    }

    let mut clean_info = info.clone();
    clean_info.insert("id".to_string(), Value::String(id.to_string()));
    if let Some(title) = info.get("title").and_then(Value::as_str) {
        clean_info.insert("title".to_string(), Value::String(title.to_string()));
    } else {
        clean_info.remove("title");
    }

    Ok(SessionFile {
        format: SESSION_FILE_FORMAT.to_string(),
        version,
        exported_at: exported_at.to_string(),
        sanitized,
        session: json!({
            "info": Value::Object(clean_info),
            "messages": Value::Array(messages),
        }),
    })
}

/// Título a usar al importar: el del fichero, salvo que falte o esté redactado.
pub fn resolve_import_title(raw: Option<&str>, fallback: &str) -> String {
    let title = raw.map(str::trim).unwrap_or("");
    if title.is_empty() || title.starts_with(SERVER_REDACTED_TITLE) {
        fallback.to_string()
    } else {
        title.to_string()
    }
}

/// Adapta la transferencia al workspace de destino: la sesión queda en su
/// carpeta y con un título utilizable, sin tocar ids ni mensajes.
pub fn prepare_import(file: &SessionFile, directory: &str, title: Option<&str>) -> ImportPayload {
    let raw_title = file
        .session
        .get("info")
        .and_then(|info| info.get("title"))
        .and_then(Value::as_str);
    let title = resolve_import_title(raw_title, title.unwrap_or(IMPORTED_TITLE));
    let mut info = file
        .session
        .get("info")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    info.insert("title".to_string(), Value::String(title));
    info.insert("location".to_string(), json!({ "directory": directory }));
    let messages = file
        .session
        .get("messages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    ImportPayload {
        info: Value::Object(info),
        messages,
        location: DirectoryLocation {
            directory: directory.to_string(),
        },
    }
}

/// Mensaje de la UI para un import fallido. El servidor responde `409` si el id
/// ya existe y `500` si los mensajes ya están en su base.
pub fn import_error_message(error: &str, session_id: &str) -> String {
    let raw = error_text(error);
    let lower = raw.to_lowercase();
    if lower.contains("already exists") || lower.contains("conflict") {
        return format!(
            "Ya existe una sesión con el identificador {session_id} en este workspace. Bórrala o importa el archivo en otro workspace."
        );
    }
    if lower.contains("unexpectedstatus: 500") || lower.contains("internal server error") {
        return "El workspace rechazó la importación: probablemente ya contiene esta sesión o sus mensajes. Borra la copia anterior e inténtalo de nuevo.".to_string();
    }
    raw
}

fn local_date_stamp(now_ms: i64) -> String {
    Timestamp::from_millisecond(now_ms)
        .map(|timestamp| {
            timestamp
                .to_zoned_datetime(TimeZone::system())
                .strftime("%Y%m%d")
                .to_string()
        })
        .unwrap_or_default()
}

/// Nombre de fichero sugerido a partir del título, la fecha y el formato del export.
pub fn suggested_session_file_name(
    title: &str,
    now_ms: i64,
    format: SessionExportFormat,
) -> String {
    let slug: String = slugify(title).chars().take(40).collect();
    let slug = slug.trim_end_matches('-');
    let stamp = local_date_stamp(now_ms);
    let extension = match format {
        SessionExportFormat::Markdown => "md",
        SessionExportFormat::Json => "json",
    };
    if slug.is_empty() {
        format!("sesion-{stamp}.{extension}")
    } else {
        format!("sesion-{slug}-{stamp}.{extension}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::chat::markdown_export::session_to_markdown;

    fn make_transfer() -> Value {
        json!({
            "info": {
                "id": "ses_1",
                "title": "Refactor de login",
                "projectID": "proj_1",
                "cost": 0.5,
                "tokens": { "input": 10, "output": 20, "reasoning": 0, "cache": { "read": 0, "write": 0 } },
                "time": { "created": 1, "updated": 2 },
                "location": { "directory": "/tmp/demo" }
            },
            "messages": [
                { "id": "msg_1", "type": "user", "text": "hola", "time": { "created": 1 } },
                { "id": "msg_2", "type": "assistant", "content": [{ "type": "text", "text": "buenas" }] }
            ]
        })
    }

    fn make_file_json(overrides: Value) -> String {
        let file = create_session_file(&make_transfer(), true, date_utc_2026_11_23());
        let mut value = serde_json::to_value(&file).unwrap();
        if let (Some(root), Some(extra)) = (value.as_object_mut(), overrides.as_object()) {
            for (key, inner) in extra {
                root.insert(key.clone(), inner.clone());
            }
        }
        serde_json::to_string(&value).unwrap()
    }

    fn date_utc_2026_11_23() -> i64 {
        "2026-11-23T00:00:00Z"
            .parse::<Timestamp>()
            .unwrap()
            .as_millisecond()
    }

    #[test]
    fn serializa_sobre_versionado_y_lo_vuelve_a_leer() {
        let file = create_session_file(&make_transfer(), true, 0);
        let parsed = parse_session_file(&serialize_session_file(&file)).unwrap();
        assert_eq!(parsed.format, SESSION_FILE_FORMAT);
        assert_eq!(parsed.version, SESSION_FILE_VERSION);
        assert!(parsed.sanitized);
        assert_eq!(parsed.exported_at, "1970-01-01T00:00:00.000Z");
        assert_eq!(parsed.session["info"]["id"], "ses_1");
        assert_eq!(parsed.session["messages"].as_array().unwrap().len(), 2);
        assert_eq!(parsed.session["messages"][1]["id"], "msg_2");
    }

    #[test]
    fn json_termina_en_salto_y_conserva_titulo() {
        let contents = serialize_session_file(&create_session_file(&make_transfer(), false, 0));
        assert!(contents.ends_with('\n'));
        assert!(contents.contains("\"title\": \"Refactor de login\""));
    }

    #[test]
    fn sugiere_extension_md_para_markdown() {
        let now = date_utc_2026_11_23();
        assert_eq!(
            suggested_session_file_name("Refactor de login", now, SessionExportFormat::Markdown),
            "sesion-refactor-de-login-20261123.md"
        );
        assert_eq!(
            suggested_session_file_name("Refactor de login", now, SessionExportFormat::Json),
            "sesion-refactor-de-login-20261123.json"
        );
    }

    #[test]
    fn rechaza_json_que_no_es_de_opentemplates() {
        assert_eq!(
            parse_session_file(r#"{"info":{},"messages":[]}"#),
            Err("El archivo no es una sesión de OpenTemplates.".to_string())
        );
    }

    #[test]
    fn rechaza_version_desconocida_o_no_entera() {
        let error = parse_session_file(&make_file_json(json!({ "version": 2 }))).unwrap_err();
        assert!(error.contains("versión del archivo (2)"));
        assert!(error.contains("admite la 1"));
        assert_eq!(
            parse_session_file(&make_file_json(json!({ "version": "uno" }))),
            Err("El archivo no indica una versión válida.".to_string())
        );
        assert_eq!(
            parse_session_file(&make_file_json(json!({ "version": 1.5 }))),
            Err("El archivo no indica una versión válida.".to_string())
        );
    }

    #[test]
    fn rechaza_json_invalido() {
        assert_eq!(
            parse_session_file("{no es json"),
            Err("El archivo no es JSON válido.".to_string())
        );
    }

    #[test]
    fn senala_mensaje_corrupto_por_posicion() {
        let file = create_session_file(&make_transfer(), true, 0);
        let mut value = serde_json::to_value(&file).unwrap();
        value["session"]["messages"] = json!([
            file.session["messages"][0].clone(),
            { "type": "assistant" }
        ]);
        let error = parse_session_file(&serde_json::to_string(&value).unwrap()).unwrap_err();
        assert!(error.contains("posición 2"));
    }

    #[test]
    fn rechaza_sesion_sin_id_o_mensajes_no_lista() {
        let file = create_session_file(&make_transfer(), true, 0);
        let mut no_id = serde_json::to_value(&file).unwrap();
        no_id["session"]["info"] = json!({ "title": "sin id" });
        assert_eq!(
            parse_session_file(&serde_json::to_string(&no_id).unwrap()),
            Err("La sesión del archivo no tiene identificador.".to_string())
        );

        let mut bad_messages = serde_json::to_value(&file).unwrap();
        bad_messages["session"]["messages"] = json!("ninguno");
        assert_eq!(
            parse_session_file(&serde_json::to_string(&bad_messages).unwrap()),
            Err("El archivo no contiene la lista de mensajes de la sesión.".to_string())
        );
    }

    #[test]
    fn rechaza_titulo_no_string_o_fecha_ausente() {
        let file = create_session_file(&make_transfer(), true, 0);
        let mut bad_title = serde_json::to_value(&file).unwrap();
        bad_title["session"]["info"]["title"] = json!(42);
        assert_eq!(
            parse_session_file(&serde_json::to_string(&bad_title).unwrap()),
            Err("El título de la sesión del archivo no es válido.".to_string())
        );

        let mut no_date = serde_json::to_value(&file).unwrap();
        no_date["exportedAt"] = json!("");
        assert_eq!(
            parse_session_file(&serde_json::to_string(&no_date).unwrap()),
            Err("El archivo no indica cuándo se exportó.".to_string())
        );
    }

    #[test]
    fn sanea_rutas_personales_y_del_workspace() {
        let transfer = json!({
            "info": {
                "id": "ses_1",
                "title": "Despliegue en /home/ana/proyectos/tienda",
                "location": { "directory": "/home/ana/proyectos/tienda" }
            },
            "messages": [{
                "id": "msg_1",
                "type": "user",
                "text": r"Revisa /home/ana/proyectos/tienda/src y C:\Users\ana\tienda"
            }]
        });
        let clean = sanitize_transfer(&transfer);
        assert_eq!(
            clean["info"]["title"],
            format!("Despliegue en {REDACTED_PATH}")
        );
        assert_eq!(
            clean["info"]["location"],
            json!({ "directory": REDACTED_PATH })
        );
        assert_eq!(
            clean["messages"][0]["text"],
            format!("Revisa {REDACTED_PATH} y {REDACTED_PATH}")
        );
    }

    #[test]
    fn sanea_credenciales_sin_tocar_metricas_de_tokens() {
        let transfer = json!({
            "info": make_transfer()["info"],
            "messages": [{
                "id": "msg_1",
                "type": "assistant",
                "text": "usa sk-abcdefghijklmnopqrstuvwx y ghp_abcdefghijklmnopqrstuvwxyz0123456789",
                "content": [{
                    "type": "tool",
                    "input": { "authorization": "Bearer abc.def.ghi", "args": "gh auth" }
                }]
            }]
        });
        let clean = sanitize_transfer(&transfer);
        assert_eq!(
            clean["messages"][0]["text"],
            format!("usa {REDACTED_SECRET} y {REDACTED_SECRET}")
        );
        assert_eq!(
            clean["messages"][0]["content"][0]["input"],
            json!({ "authorization": REDACTED_SECRET, "args": "gh auth" })
        );
        assert_eq!(clean["info"]["tokens"], transfer["info"]["tokens"]);
    }

    #[test]
    fn no_modifica_la_transferencia_original_y_respeta_sin_sanear() {
        let mut transfer = make_transfer();
        transfer["info"]["title"] = json!("En /home/ana/tienda");
        sanitize_transfer(&transfer);
        assert_eq!(transfer["info"]["title"], "En /home/ana/tienda");

        let file = create_session_file(&transfer, false, 0);
        assert_eq!(file.session["info"]["title"], "En /home/ana/tienda");
        assert_eq!(
            file.session["info"]["location"],
            json!({ "directory": "/tmp/demo" })
        );
    }

    #[test]
    fn bearer_solo_se_redacta_si_el_token_tiene_digito_o_simbolo() {
        assert_eq!(scrub_text("Bearer abcdefghijkl"), "Bearer abcdefghijkl");
        assert_eq!(scrub_text("Bearer abcdefgh1234"), REDACTED_SECRET);
    }

    #[test]
    fn texto_saneado_no_filtra_rutas_ni_credenciales_al_markdown() {
        let transfer = json!({
            "info": { "id": "ses_1", "title": "Privada", "location": { "directory": "/home/ana/repo" } },
            "messages": [{
                "id": "msg_1",
                "type": "user",
                "text": "Mira /home/ana/repo y usa sk-abcdefghijklmnopqr"
            }]
        });
        let markdown = session_to_markdown(&sanitize_transfer(&transfer));
        assert!(!markdown.contains("/home/ana"));
        assert!(!markdown.contains("sk-abcdefghijklmnopqr"));
        assert!(markdown.contains(REDACTED_PATH));
        assert!(markdown.contains(REDACTED_SECRET));
    }

    #[test]
    fn prepara_import_al_workspace_de_destino() {
        let file = create_session_file(&make_transfer(), true, 0);
        let payload = prepare_import(&file, "/tmp/otro", Some("Importada · Otro"));
        assert_eq!(payload.info["id"], "ses_1");
        assert_eq!(payload.info["title"], "Refactor de login");
        assert_eq!(
            payload.info["location"],
            json!({ "directory": "/tmp/otro" })
        );
        assert_eq!(payload.location.directory, "/tmp/otro");
        assert_eq!(payload.messages.len(), 2);
    }

    #[test]
    fn recupera_titulo_redactado_o_vacio() {
        let mut transfer = make_transfer();
        transfer["info"]["title"] = json!("[redacted:session-title:ses_1]");
        let file = create_session_file(&transfer, true, 0);
        assert_eq!(
            prepare_import(&file, "/tmp/otro", None).info["title"],
            IMPORTED_TITLE
        );

        let mut empty = make_transfer();
        empty["info"]["title"] = json!("   ");
        let file = create_session_file(&empty, true, 0);
        assert_eq!(
            prepare_import(&file, "/tmp/otro", None).info["title"],
            IMPORTED_TITLE
        );
    }

    #[test]
    fn explica_errores_de_importacion() {
        let collision = import_error_message("Session already exists: ses_1", "ses_1");
        assert!(collision.contains("Ya existe una sesión con el identificador ses_1"));
        assert!(collision.contains("Bórrala o importa el archivo en otro workspace"));

        let rejected = import_error_message("UnexpectedStatus: 500", "ses_1");
        assert!(rejected.contains("rechazó la importación"));
        assert!(rejected.contains("Borra la copia anterior"));

        assert_eq!(
            import_error_message("sin conexión", "ses_1"),
            "sin conexión"
        );
    }

    #[test]
    fn nombre_de_fichero_sugerido_con_slug_y_fecha() {
        let now = date_utc_2026_11_23();
        assert_eq!(
            suggested_session_file_name("Refactor de sesión ñ", now, SessionExportFormat::Json),
            "sesion-refactor-de-sesion-n-20261123.json"
        );
        let jan_5 = "2026-01-05T00:00:00Z"
            .parse::<Timestamp>()
            .unwrap()
            .as_millisecond();
        assert_eq!(
            suggested_session_file_name("***", jan_5, SessionExportFormat::Json),
            "sesion-20260105.json"
        );
    }
}
