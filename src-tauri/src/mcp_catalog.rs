//! Catálogo de MCPs: fuente integrada, fuentes JSON persistentes y fusión del
//! servidor elegido en la configuración global de opencode.
//!
//! La fuente por defecto viene empaquetada (`mcp_catalog_default.json`) y no
//! toca la red. Una fuente añadida se descarga con timeout y límite de tamaño.
//! Instalar escribe en `mcp` de la config global; si el fichero es JSONC se
//! guarda una copia `<ruta>.bak` antes de reescribirlo como JSON.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tauri::State;

use crate::state::AppState;

const STORE_FILE: &str = "mcp-catalog-sources.json";
const STORE_VERSION: u32 = 1;
const DEFAULT_SOURCE_ID: &str = "default";
const MAX_SOURCES: usize = 50;
const MAX_SOURCE_NAME: usize = 120;
const MAX_ENTRIES: usize = 200;
const MAX_SERVER_NAME: usize = 64;
const MAX_DESCRIPTION: usize = 600;
const MAX_CATEGORIES: usize = 12;
const MAX_CATEGORY_LENGTH: usize = 40;
const MAX_COMMAND_PARTS: usize = 64;
const MAX_SOURCE_BYTES: u64 = 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCatalogSource {
    pub id: String,
    pub name: String,
    /// `null` es la fuente integrada; si no, URL http(s) del JSON.
    #[serde(default)]
    pub url: Option<String>,
    /// Segundos desde epoch.
    #[serde(default)]
    pub added_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum McpCatalogAuth {
    None,
    Token {
        header: String,
        #[serde(default)]
        prefix: Option<String>,
        #[serde(default)]
        optional: bool,
        #[serde(default)]
        help_url: Option<String>,
    },
}

fn default_auth() -> McpCatalogAuth {
    McpCatalogAuth::None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCatalogEntry {
    /// Nombre del servidor en la config; único dentro de la fuente.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default = "default_auth")]
    pub auth: McpCatalogAuth,
    /// Config final del servidor: remoto con `url` o local con `command`.
    pub config: Value,
    #[serde(default)]
    pub source_id: String,
    #[serde(default)]
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpInstallResult {
    pub id: String,
    /// `installed`, `overwritten`, `skipped` o `error`.
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCatalogInstallOutcome {
    pub results: Vec<McpInstallResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SourceStore {
    version: u32,
    sources: Vec<McpCatalogSource>,
}

#[derive(Debug, Deserialize)]
struct CatalogFile {
    version: u32,
    mcps: Vec<McpCatalogEntry>,
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn default_sources() -> Vec<McpCatalogSource> {
    vec![McpCatalogSource {
        id: DEFAULT_SOURCE_ID.into(),
        name: "Catálogo integrado".into(),
        url: None,
        added_at: now_seconds(),
    }]
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && !id.starts_with('.')
        && id != "."
        && id != ".."
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

/// Nombre de servidor que opencode acepta en `mcp`.
fn normalize_server_name(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() || value.len() > MAX_SERVER_NAME {
        return Err(format!(
            "El id del servidor debe tener entre 1 y {MAX_SERVER_NAME} caracteres."
        ));
    }
    if value.contains("..")
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!(
            "El id «{value}» solo admite letras, números, «_» y «-»."
        ));
    }
    Ok(value.to_string())
}

fn normalize_url(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("La URL está vacía.".into());
    }
    if value.starts_with('-') || value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("La URL no puede llevar espacios, control ni empezar por «-».".into());
    }
    let parsed =
        reqwest::Url::parse(value).map_err(|_| format!("La URL «{value}» no es válida."))?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("La URL debe ser http(s).".into());
    }
    if parsed.host_str().unwrap_or_default().is_empty() {
        return Err("La URL no tiene host.".into());
    }
    Ok(parsed.to_string())
}

fn validate_auth(auth: &McpCatalogAuth) -> Result<(), String> {
    if let McpCatalogAuth::Token {
        header,
        prefix: _,
        optional: _,
        help_url,
    } = auth
    {
        let header = header.trim();
        if header.is_empty()
            || !header
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err("El header del token solo admite letras, números y «-».".into());
        }
        if let Some(url) = help_url.as_deref().filter(|url| !url.trim().is_empty()) {
            normalize_url(url)?;
        }
    }
    Ok(())
}

fn validate_config(config: &Value) -> Result<(), String> {
    let Some(object) = config.as_object() else {
        return Err("La config del MCP debe ser un objeto.".into());
    };
    match object.get("type").and_then(Value::as_str) {
        Some("remote") => {
            let Some(url) = object.get("url").and_then(Value::as_str) else {
                return Err("Un MCP remoto necesita «url».".into());
            };
            normalize_url(url)?;
        }
        Some("local") => {
            let Some(command) = object.get("command").and_then(Value::as_array) else {
                return Err("Un MCP local necesita un «command» no vacío.".into());
            };
            if command.is_empty() || command.len() > MAX_COMMAND_PARTS {
                return Err(format!(
                    "El comando debe tener entre 1 y {MAX_COMMAND_PARTS} partes."
                ));
            }
            if command
                .iter()
                .any(|part| part.as_str().map(str::trim).unwrap_or_default().is_empty())
            {
                return Err("Cada parte del comando debe ser texto no vacío.".into());
            }
        }
        _ => return Err("La config debe tener type «remote» o «local».".into()),
    }
    Ok(())
}

fn validate_entry(entry: &McpCatalogEntry) -> Result<(), String> {
    normalize_server_name(&entry.id)?;
    let name = entry.name.trim();
    if name.is_empty() || name.chars().count() > MAX_SOURCE_NAME {
        return Err(format!(
            "El nombre del MCP debe tener entre 1 y {MAX_SOURCE_NAME} caracteres."
        ));
    }
    if entry.description.chars().count() > MAX_DESCRIPTION {
        return Err(format!(
            "La descripción de «{}» pasa de {MAX_DESCRIPTION} caracteres.",
            entry.id
        ));
    }
    if let Some(homepage) = entry
        .homepage
        .as_deref()
        .filter(|url| !url.trim().is_empty())
    {
        normalize_url(homepage)?;
    }
    if entry.categories.len() > MAX_CATEGORIES {
        return Err(format!(
            "«{}» pasa de {MAX_CATEGORIES} categorías.",
            entry.id
        ));
    }
    if entry.categories.iter().any(|category| {
        category.trim().is_empty() || category.chars().count() > MAX_CATEGORY_LENGTH
    }) {
        return Err(format!(
            "Las categorías de «{}» deben ser textos de hasta {MAX_CATEGORY_LENGTH} caracteres.",
            entry.id
        ));
    }
    validate_auth(&entry.auth)?;
    validate_config(&entry.config)
}

/// Parsea y valida el JSON de una fuente. `source_id` se rellena al escanear.
fn parse_catalog(raw: &str) -> Result<Vec<McpCatalogEntry>, String> {
    let file: CatalogFile = serde_json::from_str(raw)
        .map_err(|error| format!("El catálogo de MCPs no es JSON válido: {error}"))?;
    if file.version != 1 {
        return Err("El catálogo debe declarar version: 1.".into());
    }
    if file.mcps.len() > MAX_ENTRIES {
        return Err(format!(
            "El catálogo admite como máximo {MAX_ENTRIES} MCPs."
        ));
    }
    let mut seen = HashSet::new();
    for entry in &file.mcps {
        validate_entry(entry)?;
        if !seen.insert(entry.id.clone()) {
            return Err(format!("Hay dos MCPs con el id «{}».", entry.id));
        }
    }
    Ok(file.mcps)
}

fn decorate(
    mut entries: Vec<McpCatalogEntry>,
    source: &McpCatalogSource,
    installed: &HashSet<String>,
) -> Vec<McpCatalogEntry> {
    for entry in &mut entries {
        entry.source_id = source.id.clone();
        entry.installed = installed.contains(&entry.id);
    }
    entries.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    entries
}

fn validate_source(source: &McpCatalogSource) -> Result<(), String> {
    if !is_safe_id(&source.id) {
        return Err(format!("Id de fuente no válido: «{}».", source.id));
    }
    let name = source.name.trim();
    if name.is_empty() || name.chars().count() > MAX_SOURCE_NAME {
        return Err(format!(
            "El nombre de la fuente debe tener entre 1 y {MAX_SOURCE_NAME} caracteres."
        ));
    }
    if let Some(url) = source.url.as_deref() {
        normalize_url(url)?;
    }
    Ok(())
}

fn validate_sources(sources: &[McpCatalogSource]) -> Result<(), String> {
    if sources.len() > MAX_SOURCES {
        return Err(format!(
            "El catálogo admite como máximo {MAX_SOURCES} fuentes."
        ));
    }
    let mut ids = HashSet::new();
    let mut urls = HashSet::new();
    let mut built_in = 0usize;
    for source in sources {
        validate_source(source)?;
        if !ids.insert(source.id.clone()) {
            return Err(format!("Hay dos fuentes con el id «{}».", source.id));
        }
        match source.url.as_deref() {
            None => built_in += 1,
            Some(url) => {
                if !urls.insert(url.to_lowercase()) {
                    return Err(format!("La URL «{url}» ya está en el catálogo."));
                }
            }
        }
    }
    if built_in > 1 {
        return Err("Solo puede haber una fuente integrada.".into());
    }
    Ok(())
}

pub fn load_sources(data_dir: &Path) -> Result<Vec<McpCatalogSource>, String> {
    let path = data_dir.join(STORE_FILE);
    if !path.exists() {
        let sources = default_sources();
        write_sources(data_dir, &sources)?;
        return Ok(sources);
    }
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
    let store: SourceStore = serde_json::from_str(&raw)
        .map_err(|error| format!("El catálogo de MCPs no es válido: {error}"))?;
    validate_sources(&store.sources)?;
    Ok(store.sources)
}

fn write_sources(data_dir: &Path, sources: &[McpCatalogSource]) -> Result<(), String> {
    validate_sources(sources)?;
    let store = SourceStore {
        version: STORE_VERSION,
        sources: sources.to_vec(),
    };
    crate::store::write_json(data_dir, STORE_FILE, &store)
}

pub fn save_sources(
    data_dir: &Path,
    sources: &[McpCatalogSource],
) -> Result<Vec<McpCatalogSource>, String> {
    write_sources(data_dir, sources)?;
    Ok(sources.to_vec())
}

fn installed_names() -> HashSet<String> {
    crate::config::list_mcps()
        .into_iter()
        .map(|mcp| mcp.name)
        .collect()
}

async fn fetch_catalog(url: &str) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        .build()
        .map_err(|error| format!("No se pudo preparar la descarga: {error}"))?;
    let response = client
        .get(url)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await
        .map_err(|error| format!("No se pudo descargar {url}: {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "La fuente respondió {} al descargar {url}.",
            response.status()
        ));
    }
    if let Some(length) = response.content_length()
        && length > MAX_SOURCE_BYTES
    {
        return Err(format!(
            "La fuente pasa de {} MB.",
            MAX_SOURCE_BYTES / (1024 * 1024)
        ));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("No se pudo leer la fuente {url}: {error}"))?;
    if bytes.len() as u64 > MAX_SOURCE_BYTES {
        return Err(format!(
            "La fuente pasa de {} MB.",
            MAX_SOURCE_BYTES / (1024 * 1024)
        ));
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| "La fuente no es texto UTF-8 válido.".to_string())
}

pub async fn scan_source(source: &McpCatalogSource) -> Result<Vec<McpCatalogEntry>, String> {
    validate_source(source)?;
    let installed = installed_names();
    let raw = match source.url.as_deref() {
        None => include_str!("mcp_catalog_default.json").to_string(),
        Some(url) => fetch_catalog(url).await?,
    };
    let entries = parse_catalog(&raw)?;
    Ok(decorate(entries, source, &installed))
}

fn mcp_target(global: &mut Value) -> &mut Map<String, Value> {
    if !global.is_object() {
        *global = json!({});
    }
    let root = global.as_object_mut().expect("objeto recién creado");
    if !root.get("mcp").is_some_and(Value::is_object) {
        root.insert("mcp".into(), json!({ "servers": {} }));
    }
    let mcp = root
        .get_mut("mcp")
        .and_then(Value::as_object_mut)
        .expect("mcp es objeto");
    if mcp.contains_key("servers") {
        if !mcp.get("servers").is_some_and(Value::is_object) {
            mcp.insert("servers".into(), json!({}));
        }
        mcp.get_mut("servers")
            .and_then(Value::as_object_mut)
            .expect("servers es objeto")
    } else {
        mcp
    }
}

fn resolve_config(entry: &McpCatalogEntry, policy_token: Option<&String>) -> Result<Value, String> {
    let mut config = entry.config.clone();
    if let McpCatalogAuth::Token {
        header,
        prefix,
        optional,
        ..
    } = &entry.auth
    {
        let token = policy_token.map(|value| value.trim()).unwrap_or_default();
        if token.is_empty() {
            if !*optional {
                return Err(format!(
                    "El MCP «{}» necesita un token para el header {header}.",
                    entry.id
                ));
            }
        } else {
            let object = config
                .as_object_mut()
                .ok_or_else(|| "La config del MCP debe ser un objeto.".to_string())?;
            let headers = object
                .entry("headers")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| format!("Los headers de «{}» deben ser un objeto.", entry.id))?;
            headers.insert(
                header.clone(),
                Value::String(format!("{}{}", prefix.clone().unwrap_or_default(), token)),
            );
        }
    }
    Ok(config)
}

fn merge_entries(
    global: &mut Value,
    entries: &[McpCatalogEntry],
    policy: &str,
    tokens: &HashMap<String, String>,
) -> Result<Vec<McpInstallResult>, String> {
    if !matches!(policy, "skip" | "overwrite") {
        return Err("La política debe ser «skip» u «overwrite».".into());
    }
    let mut results = Vec::with_capacity(entries.len());
    for entry in entries {
        let id = entry.id.clone();
        let error = |message: String| McpInstallResult {
            id: id.clone(),
            status: "error".into(),
            message: Some(message),
        };
        if let Err(message) = validate_entry(entry) {
            results.push(error(message));
            continue;
        }
        let existed = mcp_target(global).contains_key(&id);
        if existed && policy == "skip" {
            results.push(McpInstallResult {
                id,
                status: "skipped".into(),
                message: None,
            });
            continue;
        }
        let config = match resolve_config(entry, tokens.get(&id)) {
            Ok(config) => config,
            Err(message) => {
                results.push(error(message));
                continue;
            }
        };
        mcp_target(global).insert(id.clone(), config);
        results.push(McpInstallResult {
            id,
            status: if existed { "overwritten" } else { "installed" }.into(),
            message: None,
        });
    }
    Ok(results)
}

fn config_path_for_write() -> PathBuf {
    crate::config::global_config_path()
        .unwrap_or_else(|| crate::config::global_config_dir().join("opencode.json"))
}

fn backup_path(path: &Path) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(".bak");
    PathBuf::from(value)
}

fn write_config(path: &Path, global: &Value) -> Result<(), String> {
    let pretty = serde_json::to_string_pretty(global)
        .map_err(|error| format!("No se pudo serializar la config: {error}"))?;
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "opencode.json".into());
    let tmp = path.with_file_name(format!(".{file_name}.tmp"));
    fs::write(&tmp, pretty)
        .map_err(|error| format!("No se pudo escribir {}: {error}", tmp.display()))?;
    fs::rename(&tmp, path)
        .map_err(|error| format!("No se pudo mover la config a {}: {error}", path.display()))
}

/// Fusiona las entradas en un fichero de config concreto. Separado del comando
/// para probar la escritura, la copia y la forma del bloque `mcp` sin tocar la
/// configuración real del usuario.
fn install_into_path(
    path: &Path,
    entries: &[McpCatalogEntry],
    policy: &str,
    tokens: &HashMap<String, String>,
) -> Result<McpCatalogInstallOutcome, String> {
    let existed = path.exists();
    let mut global = if existed {
        let raw = fs::read_to_string(path)
            .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
        let value: Value = json5::from_str(&raw)
            .map_err(|error| format!("El config {} no es válido: {error}", path.display()))?;
        if !value.is_object() {
            return Err(format!("El config {} no es un objeto.", path.display()));
        }
        value
    } else {
        json!({})
    };

    let results = merge_entries(&mut global, entries, policy, tokens)?;
    let changed = results
        .iter()
        .any(|result| result.status == "installed" || result.status == "overwritten");
    if !changed {
        return Ok(McpCatalogInstallOutcome {
            results,
            notice: None,
        });
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("No se pudo crear {}: {error}", parent.display()))?;
    }
    let mut notice = None;
    if existed {
        let backup = backup_path(path);
        fs::copy(path, &backup).map_err(|error| {
            format!(
                "No se pudo guardar la copia de seguridad {}: {error}",
                backup.display()
            )
        })?;
        let is_jsonc = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonc"));
        if is_jsonc {
            notice = Some(format!(
                "Copia de seguridad en {}. Al reescribir el JSONC se pierden los comentarios y el formato original.",
                backup.display()
            ));
        }
    }
    write_config(path, &global)?;
    Ok(McpCatalogInstallOutcome { results, notice })
}

pub fn install(
    entries: &[McpCatalogEntry],
    policy: &str,
    tokens: &HashMap<String, String>,
) -> Result<McpCatalogInstallOutcome, String> {
    if entries.len() > MAX_ENTRIES {
        return Err(format!(
            "No se pueden instalar más de {MAX_ENTRIES} MCPs de una vez."
        ));
    }
    install_into_path(&config_path_for_write(), entries, policy, tokens)
}

#[tauri::command]
pub fn mcp_catalog_sources(state: State<'_, AppState>) -> Result<Vec<McpCatalogSource>, String> {
    load_sources(&state.data_dir)
}

#[tauri::command]
pub fn save_mcp_catalog_sources(
    state: State<'_, AppState>,
    sources: Vec<McpCatalogSource>,
) -> Result<Vec<McpCatalogSource>, String> {
    save_sources(&state.data_dir, &sources)
}

#[tauri::command]
pub fn restore_mcp_catalog_sources(
    state: State<'_, AppState>,
) -> Result<Vec<McpCatalogSource>, String> {
    let sources = default_sources();
    save_sources(&state.data_dir, &sources)
}

#[tauri::command]
pub async fn mcp_catalog_scan(source: McpCatalogSource) -> Result<Vec<McpCatalogEntry>, String> {
    scan_source(&source).await
}

#[tauri::command]
pub fn mcp_catalog_install(
    entries: Vec<McpCatalogEntry>,
    policy: String,
    tokens: HashMap<String, String>,
) -> Result<McpCatalogInstallOutcome, String> {
    install(&entries, &policy, &tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "opentemplates-mcp-{label}-{}",
            uuid::Uuid::new_v4()
        ))
    }

    fn source(url: Option<&str>) -> McpCatalogSource {
        McpCatalogSource {
            id: "fixture".into(),
            name: "Fixture".into(),
            url: url.map(str::to_string),
            added_at: 1,
        }
    }

    fn remote_entry(id: &str) -> McpCatalogEntry {
        McpCatalogEntry {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            homepage: None,
            categories: Vec::new(),
            auth: McpCatalogAuth::None,
            config: json!({ "type": "remote", "url": "https://example.com/mcp" }),
            source_id: "fixture".into(),
            installed: false,
        }
    }

    fn token_entry(id: &str, optional: bool) -> McpCatalogEntry {
        McpCatalogEntry {
            auth: McpCatalogAuth::Token {
                header: "Authorization".into(),
                prefix: Some("Bearer ".into()),
                optional,
                help_url: None,
            },
            ..remote_entry(id)
        }
    }

    #[test]
    fn la_fuente_integrada_es_valida_y_trae_los_mcps_empaquetados() {
        let entries =
            parse_catalog(include_str!("mcp_catalog_default.json")).expect("fuente por defecto");
        let ids: Vec<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids.len(), 22);
        assert_eq!(ids[0], "atlassian-rovo");
        assert!(ids.contains(&"context7"));
        assert!(ids.contains(&"figma"));
        assert!(ids.contains(&"vercel"));
        assert!(entries.iter().all(|entry| !entry.installed));
    }

    #[test]
    fn rechaza_json_invalido_duplicados_y_catalogos_demasiado_grandes() {
        assert!(parse_catalog("nada").is_err());
        assert!(parse_catalog(r#"{"version":2,"mcps":[]}"#).is_err());
        assert!(parse_catalog(r#"{"version":1,"mcps":[{"id":"a"}]}"#).is_err());
        assert!(
            parse_catalog(
                r#"{"version":1,"mcps":[
                    {"id":"a","name":"A","config":{"type":"remote","url":"https://a.example/mcp"}},
                    {"id":"a","name":"B","config":{"type":"remote","url":"https://b.example/mcp"}}
                ]}"#
            )
            .is_err()
        );
        let mut entries = Vec::new();
        for index in 0..=MAX_ENTRIES {
            entries.push(json!({
                "id": format!("mcp{index}"),
                "name": format!("MCP {index}"),
                "config": { "type": "remote", "url": "https://example.com/mcp" }
            }));
        }
        let raw = json!({ "version": 1, "mcps": entries }).to_string();
        assert!(parse_catalog(&raw).is_err());
    }

    #[test]
    fn valida_nombres_de_servidor_y_configs() {
        assert_eq!(normalize_server_name("context7").unwrap(), "context7");
        assert!(normalize_server_name("con texto").is_err());
        assert!(normalize_server_name("a..b").is_err());
        assert!(normalize_server_name(&"x".repeat(MAX_SERVER_NAME + 1)).is_err());
        assert!(validate_config(&json!({ "type": "remote", "url": "https://x.dev/mcp" })).is_ok());
        assert!(validate_config(&json!({ "type": "remote", "url": "file:///tmp/x" })).is_err());
        assert!(
            validate_config(&json!({ "type": "local", "command": ["npx", "-y", "pkg"] })).is_ok()
        );
        assert!(validate_config(&json!({ "type": "local", "command": [] })).is_err());
        assert!(validate_config(&json!({ "type": "otro" })).is_err());
    }

    #[test]
    fn fusiona_en_un_mcp_directo_y_en_mcp_servers() {
        let entries = vec![remote_entry("nuevo")];

        let mut direct =
            json!({ "mcp": { "viejo": { "type": "remote", "url": "https://viejo.dev/mcp" } } });
        let results = merge_entries(&mut direct, &entries, "skip", &HashMap::new()).unwrap();
        assert_eq!(results[0].status, "installed");
        assert!(direct["mcp"]["nuevo"].is_object());
        assert!(direct["mcp"]["viejo"].is_object());

        let mut nested = json!({ "mcp": { "servers": { "viejo": { "type": "remote", "url": "https://viejo.dev/mcp" } } } });
        let results = merge_entries(&mut nested, &entries, "skip", &HashMap::new()).unwrap();
        assert_eq!(results[0].status, "installed");
        assert!(nested["mcp"]["servers"]["nuevo"].is_object());
        assert!(nested["mcp"]["servers"]["viejo"].is_object());

        let mut empty = json!({});
        merge_entries(&mut empty, &entries, "skip", &HashMap::new()).unwrap();
        assert!(empty["mcp"]["servers"]["nuevo"].is_object());
    }

    #[test]
    fn respeta_la_colision_con_skip_o_overwrite() {
        let entries = vec![remote_entry("nuevo")];
        let mut global =
            json!({ "mcp": { "nuevo": { "type": "remote", "url": "https://viejo.dev/mcp" } } });
        let skipped = merge_entries(&mut global, &entries, "skip", &HashMap::new()).unwrap();
        assert_eq!(skipped[0].status, "skipped");
        assert_eq!(global["mcp"]["nuevo"]["url"], "https://viejo.dev/mcp");

        let overwritten =
            merge_entries(&mut global, &entries, "overwrite", &HashMap::new()).unwrap();
        assert_eq!(overwritten[0].status, "overwritten");
        assert_eq!(global["mcp"]["nuevo"]["url"], "https://example.com/mcp");
    }

    #[test]
    fn aplica_el_token_al_header_y_exige_los_obligatorios() {
        let mut global = json!({});
        let mut tokens = HashMap::new();
        tokens.insert("con-token".to_string(), "abc123".to_string());
        let mut config = merge_entries(
            &mut global,
            &[token_entry("con-token", false)],
            "skip",
            &tokens,
        )
        .unwrap();
        assert_eq!(config[0].status, "installed");
        assert_eq!(
            global["mcp"]["servers"]["con-token"]["headers"]["Authorization"],
            "Bearer abc123"
        );

        let missing = merge_entries(
            &mut global,
            &[token_entry("sin-token", false)],
            "skip",
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(missing[0].status, "error");

        tokens.remove("con-token");
        config = merge_entries(
            &mut global,
            &[token_entry("opcional", true)],
            "skip",
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(config[0].status, "installed");
        assert!(
            global["mcp"]["servers"]["opcional"]
                .get("headers")
                .is_none()
        );
    }

    #[test]
    fn escribe_la_config_temporal_con_copia_si_es_jsonc() {
        let dir = temp_dir("jsonc");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("opencode.jsonc");
        fs::write(
            &path,
            "// comentario del usuario\n{ \"mcp\": { \"servers\": { \"viejo\": { \"type\": \"remote\", \"url\": \"https://viejo.dev/mcp\" } } } }\n",
        )
        .unwrap();

        let outcome =
            install_into_path(&path, &[remote_entry("nuevo")], "skip", &HashMap::new()).unwrap();
        assert_eq!(outcome.results[0].status, "installed");
        assert!(outcome.notice.unwrap().contains("comentarios"));
        let backup = dir.join("opencode.jsonc.bak");
        assert!(
            fs::read_to_string(&backup)
                .unwrap()
                .contains("comentario del usuario")
        );
        let written: Value = json5::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(written["mcp"]["servers"]["nuevo"].is_object());
        assert!(written["mcp"]["servers"]["viejo"].is_object());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn crea_la_config_si_no_existe_y_no_pisa_un_json_roto() {
        let dir = temp_dir("config");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("opencode.json");
        install_into_path(&path, &[remote_entry("nuevo")], "skip", &HashMap::new()).unwrap();
        let written: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(written["mcp"]["servers"]["nuevo"].is_object());

        fs::write(&path, "{ roto").unwrap();
        let error = install_into_path(&path, &[remote_entry("otro")], "skip", &HashMap::new());
        assert!(error.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ roto");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn las_fuentes_se_siembran_y_se_restauran() {
        let dir = temp_dir("fuentes");
        let sources = load_sources(&dir).unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].id, DEFAULT_SOURCE_ID);
        assert!(sources[0].url.is_none());
        assert!(dir.join(STORE_FILE).exists());

        let mut custom = sources.clone();
        custom.push(source(Some("https://example.com/catalogo.json")));
        save_sources(&dir, &custom).unwrap();
        assert_eq!(load_sources(&dir).unwrap().len(), 2);

        let restored = save_sources(&dir, &default_sources()).unwrap();
        assert_eq!(restored.len(), 1);
        assert_eq!(load_sources(&dir).unwrap().len(), 1);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn valida_fuentes_y_marca_instalados() {
        assert!(normalize_url("https://example.com/catalogo.json").is_ok());
        assert!(normalize_url("ftp://example.com/catalogo.json").is_err());
        assert!(validate_sources(&[source(Some("file:///tmp/x.json"))]).is_err());
        assert!(validate_sources(&[source(None), source(None)]).is_err());
        assert!(
            validate_sources(&[
                source(Some("https://a.dev/c.json")),
                source(Some("https://A.dev/c.json"))
            ])
            .is_err()
        );

        let mut installed = HashSet::new();
        installed.insert("deepwiki".to_string());
        let entries = decorate(
            parse_catalog(include_str!("mcp_catalog_default.json")).unwrap(),
            &source(None),
            &installed,
        );
        let deepwiki = entries.iter().find(|entry| entry.id == "deepwiki").unwrap();
        assert!(deepwiki.installed);
        assert_eq!(deepwiki.source_id, "fixture");
        assert!(
            !entries
                .iter()
                .find(|entry| entry.id == "context7")
                .unwrap()
                .installed
        );
    }
}
