//! Catálogo de plugins: fuente integrada, fuentes JSON persistentes y fusión de
//! package specs en `plugins` de la configuración global de opencode.
//!
//! La fuente por defecto viene empaquetada (`plugin_catalog_default.json`) y no
//! toca la red. Una fuente añadida se descarga con timeout y límite de tamaño.
//! Instalar solo añade el package spec: opencode lo descarga y lo ejecuta al
//! arrancar. Si el config es JSONC se guarda una copia `<ruta>.bak` antes de
//! reescribirlo como JSON.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::State;

use crate::state::AppState;

const STORE_FILE: &str = "plugin-catalog-sources.json";
const STORE_VERSION: u32 = 1;
const DEFAULT_SOURCE_ID: &str = "default";
const MAX_SOURCES: usize = 50;
const MAX_SOURCE_NAME: usize = 120;
const MAX_ENTRIES: usize = 200;
const MAX_ENTRY_ID: usize = 80;
const MAX_DESCRIPTION: usize = 600;
const MAX_CATEGORIES: usize = 12;
const MAX_CATEGORY_LENGTH: usize = 40;
const MAX_PACKAGE_SPEC: usize = 300;
const MAX_SOURCE_BYTES: u64 = 1024 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginCatalogSource {
    pub id: String,
    pub name: String,
    /// `null` es la fuente integrada; si no, URL http(s) del JSON.
    #[serde(default)]
    pub url: Option<String>,
    /// Segundos desde epoch.
    #[serde(default)]
    pub added_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginCatalogEntry {
    /// Id estable dentro de la fuente.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Package spec: npm, scoped, versión o target git.
    #[serde(rename = "packageSpec", alias = "package")]
    pub package_spec: String,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub source_id: String,
    #[serde(default)]
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInstallResult {
    pub id: String,
    /// `installed`, `overwritten`, `skipped` o `error`.
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginCatalogInstallOutcome {
    pub results: Vec<PluginInstallResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SourceStore {
    version: u32,
    sources: Vec<PluginCatalogSource>,
}

#[derive(Debug, Deserialize)]
struct CatalogFile {
    version: u32,
    plugins: Vec<PluginCatalogEntry>,
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn default_sources() -> Vec<PluginCatalogSource> {
    vec![PluginCatalogSource {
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

fn normalize_entry_id(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() || value.len() > MAX_ENTRY_ID {
        return Err(format!(
            "El id del plugin debe tener entre 1 y {MAX_ENTRY_ID} caracteres."
        ));
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!(
            "El id «{value}» solo admite letras, números, «_» y «-»."
        ));
    }
    Ok(value.to_string())
}

/// El package spec se escribe en la config; no pasa por un shell. Se rechazan
/// espacios, control y un guion inicial para no convertirse en un flag.
fn normalize_package_spec(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() || value.len() > MAX_PACKAGE_SPEC {
        return Err(format!(
            "El package debe tener entre 1 y {MAX_PACKAGE_SPEC} caracteres."
        ));
    }
    if value.starts_with('-') || value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("El package no puede llevar espacios, control ni empezar por «-».".into());
    }
    if !value.chars().any(|c| c.is_ascii_alphanumeric() || c == '@') {
        return Err("El package no parece un package spec válido.".into());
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

fn validate_entry(entry: &PluginCatalogEntry) -> Result<(), String> {
    normalize_entry_id(&entry.id)?;
    let name = entry.name.trim();
    if name.is_empty() || name.chars().count() > MAX_SOURCE_NAME {
        return Err(format!(
            "El nombre del plugin debe tener entre 1 y {MAX_SOURCE_NAME} caracteres."
        ));
    }
    normalize_package_spec(&entry.package_spec)?;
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
    Ok(())
}

/// Parsea y valida el JSON de una fuente. `source_id` se rellena al escanear.
fn parse_catalog(raw: &str) -> Result<Vec<PluginCatalogEntry>, String> {
    let file: CatalogFile = serde_json::from_str(raw)
        .map_err(|error| format!("El catálogo de plugins no es JSON válido: {error}"))?;
    if file.version != 1 {
        return Err("El catálogo debe declarar version: 1.".into());
    }
    if file.plugins.len() > MAX_ENTRIES {
        return Err(format!(
            "El catálogo admite como máximo {MAX_ENTRIES} plugins."
        ));
    }
    let mut ids = HashSet::new();
    let mut packages = HashSet::new();
    for entry in &file.plugins {
        validate_entry(entry)?;
        if !ids.insert(entry.id.clone()) {
            return Err(format!("Hay dos plugins con el id «{}».", entry.id));
        }
        if !packages.insert(entry.package_spec.clone()) {
            return Err(format!(
                "El package «{}» está repetido.",
                entry.package_spec
            ));
        }
    }
    Ok(file.plugins)
}

/// Package de una entrada de config: string o `{ "package": ... }`.
fn config_package(value: &Value) -> Option<&str> {
    value
        .as_str()
        .or_else(|| value.get("package").and_then(Value::as_str))
}

/// Lee los package specs configurados en `plugins` y en el `plugin` legado.
fn configured_packages() -> HashSet<String> {
    let (global, _) = crate::config::read_global_config();
    let mut found = HashSet::new();
    for key in ["plugins", "plugin"] {
        if let Some(items) = global.get(key).and_then(Value::as_array) {
            for item in items {
                if let Some(value) = config_package(item) {
                    found.insert(value.to_string());
                }
            }
        }
    }
    found
}

fn decorate(
    mut entries: Vec<PluginCatalogEntry>,
    source: &PluginCatalogSource,
    installed: &HashSet<String>,
) -> Vec<PluginCatalogEntry> {
    for entry in &mut entries {
        entry.source_id = source.id.clone();
        entry.installed = installed.contains(&entry.package_spec);
    }
    entries.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    entries
}

fn validate_source(source: &PluginCatalogSource) -> Result<(), String> {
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

fn validate_sources(sources: &[PluginCatalogSource]) -> Result<(), String> {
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

pub fn load_sources(data_dir: &Path) -> Result<Vec<PluginCatalogSource>, String> {
    let path = data_dir.join(STORE_FILE);
    if !path.exists() {
        let sources = default_sources();
        write_sources(data_dir, &sources)?;
        return Ok(sources);
    }
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
    let store: SourceStore = serde_json::from_str(&raw)
        .map_err(|error| format!("El catálogo de plugins no es válido: {error}"))?;
    validate_sources(&store.sources)?;
    Ok(store.sources)
}

fn write_sources(data_dir: &Path, sources: &[PluginCatalogSource]) -> Result<(), String> {
    validate_sources(sources)?;
    let store = SourceStore {
        version: STORE_VERSION,
        sources: sources.to_vec(),
    };
    crate::store::write_json(data_dir, STORE_FILE, &store)
}

pub fn save_sources(
    data_dir: &Path,
    sources: &[PluginCatalogSource],
) -> Result<Vec<PluginCatalogSource>, String> {
    write_sources(data_dir, sources)?;
    Ok(sources.to_vec())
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

pub async fn scan_source(source: &PluginCatalogSource) -> Result<Vec<PluginCatalogEntry>, String> {
    validate_source(source)?;
    let installed = configured_packages();
    let raw = match source.url.as_deref() {
        None => include_str!("plugin_catalog_default.json").to_string(),
        Some(url) => fetch_catalog(url).await?,
    };
    let entries = parse_catalog(&raw)?;
    Ok(decorate(entries, source, &installed))
}

fn plugins_target(global: &mut Value) -> &mut Vec<Value> {
    if !global.is_object() {
        *global = json!({});
    }
    let root = global.as_object_mut().expect("objeto recién creado");
    if !root.get("plugins").is_some_and(Value::is_array) {
        root.insert("plugins".into(), json!([]));
    }
    root.get_mut("plugins")
        .and_then(Value::as_array_mut)
        .expect("plugins es array")
}

fn merge_entries(
    global: &mut Value,
    entries: &[PluginCatalogEntry],
    policy: &str,
) -> Result<(Vec<PluginInstallResult>, bool), String> {
    if !matches!(policy, "skip" | "overwrite") {
        return Err("La política debe ser «skip» u «overwrite».".into());
    }
    let mut results = Vec::with_capacity(entries.len());
    let mut changed = false;
    for entry in entries {
        let id = entry.id.clone();
        let error = |message: String| PluginInstallResult {
            id: id.clone(),
            status: "error".into(),
            message: Some(message),
        };
        if let Err(message) = validate_entry(entry) {
            results.push(error(message));
            continue;
        }
        let target = plugins_target(global);
        let existing = target
            .iter()
            .position(|value| config_package(value) == Some(entry.package_spec.as_str()));
        if let Some(index) = existing {
            if policy == "skip" {
                results.push(PluginInstallResult {
                    id,
                    status: "skipped".into(),
                    message: None,
                });
                continue;
            }
            if target[index].as_str() != Some(entry.package_spec.as_str()) {
                target[index] = Value::String(entry.package_spec.clone());
                changed = true;
            }
            results.push(PluginInstallResult {
                id,
                status: "overwritten".into(),
                message: None,
            });
            continue;
        }
        target.push(Value::String(entry.package_spec.clone()));
        changed = true;
        results.push(PluginInstallResult {
            id,
            status: "installed".into(),
            message: None,
        });
    }
    Ok((results, changed))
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
/// para probar la escritura, la copia y la forma de `plugins` sin tocar la
/// configuración real del usuario.
fn install_into_path(
    path: &Path,
    entries: &[PluginCatalogEntry],
    policy: &str,
) -> Result<PluginCatalogInstallOutcome, String> {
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

    let (results, changed) = merge_entries(&mut global, entries, policy)?;
    if !changed {
        return Ok(PluginCatalogInstallOutcome {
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
    Ok(PluginCatalogInstallOutcome { results, notice })
}

pub fn install(
    entries: &[PluginCatalogEntry],
    policy: &str,
) -> Result<PluginCatalogInstallOutcome, String> {
    if entries.len() > MAX_ENTRIES {
        return Err(format!(
            "No se pueden instalar más de {MAX_ENTRIES} plugins de una vez."
        ));
    }
    install_into_path(&config_path_for_write(), entries, policy)
}

#[tauri::command]
pub fn plugin_catalog_sources(
    state: State<'_, AppState>,
) -> Result<Vec<PluginCatalogSource>, String> {
    load_sources(&state.data_dir)
}

#[tauri::command]
pub fn save_plugin_catalog_sources(
    state: State<'_, AppState>,
    sources: Vec<PluginCatalogSource>,
) -> Result<Vec<PluginCatalogSource>, String> {
    save_sources(&state.data_dir, &sources)
}

#[tauri::command]
pub fn restore_plugin_catalog_sources(
    state: State<'_, AppState>,
) -> Result<Vec<PluginCatalogSource>, String> {
    let sources = default_sources();
    save_sources(&state.data_dir, &sources)
}

#[tauri::command]
pub async fn plugin_catalog_scan(
    source: PluginCatalogSource,
) -> Result<Vec<PluginCatalogEntry>, String> {
    scan_source(&source).await
}

#[tauri::command]
pub fn plugin_catalog_install(
    entries: Vec<PluginCatalogEntry>,
    policy: String,
) -> Result<PluginCatalogInstallOutcome, String> {
    install(&entries, &policy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "opentemplates-plugin-{label}-{}",
            uuid::Uuid::new_v4()
        ))
    }

    fn source(url: Option<&str>) -> PluginCatalogSource {
        PluginCatalogSource {
            id: "fixture".into(),
            name: "Fixture".into(),
            url: url.map(str::to_string),
            added_at: 1,
        }
    }

    fn entry(id: &str) -> PluginCatalogEntry {
        PluginCatalogEntry {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            package_spec: format!("opencode-{id}"),
            homepage: None,
            categories: Vec::new(),
            source_id: "fixture".into(),
            installed: false,
        }
    }

    #[test]
    fn la_fuente_integrada_es_valida_y_trae_los_tres_plugins() {
        let entries =
            parse_catalog(include_str!("plugin_catalog_default.json")).expect("fuente por defecto");
        let ids: Vec<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, ["notify", "wakatime", "helicone-session"]);
        assert_eq!(entries[0].package_spec, "opencode-notify");
        assert!(entries.iter().all(|entry| !entry.installed));
    }

    #[test]
    fn rechaza_json_invalido_duplicados_y_catalogos_demasiado_grandes() {
        assert!(parse_catalog("nada").is_err());
        assert!(parse_catalog(r#"{"version":2,"plugins":[]}"#).is_err());
        assert!(parse_catalog(r#"{"version":1,"plugins":[{"id":"a"}]}"#).is_err());
        assert!(
            parse_catalog(
                r#"{"version":1,"plugins":[
                    {"id":"a","name":"A","package":"opencode-a"},
                    {"id":"b","name":"B","package":"opencode-a"}
                ]}"#
            )
            .is_err()
        );
        let mut entries = Vec::new();
        for index in 0..=MAX_ENTRIES {
            entries.push(json!({
                "id": format!("plugin{index}"),
                "name": format!("Plugin {index}"),
                "package": format!("opencode-plugin-{index}")
            }));
        }
        let raw = json!({ "version": 1, "plugins": entries }).to_string();
        assert!(parse_catalog(&raw).is_err());
    }

    #[test]
    fn valida_ids_package_specs_y_urls() {
        assert_eq!(
            normalize_entry_id("helicone-session").unwrap(),
            "helicone-session"
        );
        assert!(normalize_entry_id("con espacio").is_err());
        assert_eq!(
            normalize_package_spec("@scope/opencode-plugin@1.2.3").unwrap(),
            "@scope/opencode-plugin@1.2.3"
        );
        assert_eq!(
            normalize_package_spec("github:owner/repo").unwrap(),
            "github:owner/repo"
        );
        assert!(normalize_package_spec("-oops").is_err());
        assert!(normalize_package_spec("con espacio").is_err());
        assert!(normalize_url("https://example.com/catalog.json").is_ok());
        assert!(normalize_url("ftp://example.com/catalog.json").is_err());
    }

    #[test]
    fn fusiona_en_plugins_y_respeta_colisiones() {
        let entries = vec![entry("notify")];
        let mut global = json!({ "plugins": ["opencode-viejo"] });
        let (results, changed) = merge_entries(&mut global, &entries, "skip").unwrap();
        assert!(changed);
        assert_eq!(results[0].status, "installed");
        assert_eq!(
            global["plugins"],
            json!(["opencode-viejo", "opencode-notify"])
        );

        let (skipped, changed) = merge_entries(&mut global, &entries, "skip").unwrap();
        assert!(!changed);
        assert_eq!(skipped[0].status, "skipped");
        assert_eq!(global["plugins"].as_array().unwrap().len(), 2);

        let (overwritten, changed) = merge_entries(&mut global, &entries, "overwrite").unwrap();
        assert!(!changed);
        assert_eq!(overwritten[0].status, "overwritten");
        assert_eq!(global["plugins"].as_array().unwrap().len(), 2);

        let mut object = json!({ "plugins": [{ "package": "opencode-notify", "options": {} }] });
        let (results, changed) = merge_entries(&mut object, &entries, "overwrite").unwrap();
        assert!(changed);
        assert_eq!(results[0].status, "overwritten");
        assert_eq!(object["plugins"], json!(["opencode-notify"]));

        let mut empty = json!({});
        let (results, changed) = merge_entries(&mut empty, &entries, "skip").unwrap();
        assert!(changed);
        assert_eq!(results[0].status, "installed");
        assert_eq!(empty["plugins"], json!(["opencode-notify"]));
    }

    #[test]
    fn escribe_la_config_temporal_con_copia_si_es_jsonc() {
        let dir = temp_dir("jsonc");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("opencode.jsonc");
        fs::write(
            &path,
            "// comentario del usuario\n{ \"plugins\": [\"opencode-viejo\"] }\n",
        )
        .unwrap();

        let outcome = install_into_path(&path, &[entry("notify")], "skip").unwrap();
        assert_eq!(outcome.results[0].status, "installed");
        assert!(outcome.notice.unwrap().contains("comentarios"));
        let backup = dir.join("opencode.jsonc.bak");
        assert!(
            fs::read_to_string(&backup)
                .unwrap()
                .contains("comentario del usuario")
        );
        let written: Value = json5::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            written["plugins"],
            json!(["opencode-viejo", "opencode-notify"])
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn crea_la_config_si_no_existe_y_no_pisa_un_json_roto() {
        let dir = temp_dir("config");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("opencode.json");
        install_into_path(&path, &[entry("notify")], "skip").unwrap();
        let written: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(written["plugins"], json!(["opencode-notify"]));

        fs::write(&path, "{ roto").unwrap();
        let error = install_into_path(&path, &[entry("otro")], "skip");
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
        custom.push(source(Some("https://example.com/plugins.json")));
        save_sources(&dir, &custom).unwrap();
        assert_eq!(load_sources(&dir).unwrap().len(), 2);

        let restored = save_sources(&dir, &default_sources()).unwrap();
        assert_eq!(restored.len(), 1);
        assert_eq!(load_sources(&dir).unwrap().len(), 1);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn valida_fuentes_y_marca_instalados() {
        assert!(normalize_url("https://example.com/plugins.json").is_ok());
        assert!(validate_sources(&[source(Some("file:///tmp/plugins.json"))]).is_err());
        assert!(validate_sources(&[source(None), source(None)]).is_err());
        assert!(
            validate_sources(&[
                source(Some("https://a.dev/p.json")),
                source(Some("https://A.dev/p.json"))
            ])
            .is_err()
        );

        let mut installed = HashSet::new();
        installed.insert("opencode-wakatime".to_string());
        let entries = decorate(
            parse_catalog(include_str!("plugin_catalog_default.json")).unwrap(),
            &source(None),
            &installed,
        );
        let wakatime = entries.iter().find(|entry| entry.id == "wakatime").unwrap();
        assert!(wakatime.installed);
        assert_eq!(wakatime.source_id, "fixture");
        assert!(
            !entries
                .iter()
                .find(|entry| entry.id == "notify")
                .unwrap()
                .installed
        );
    }
}
