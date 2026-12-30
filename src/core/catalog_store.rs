//! Persistencia, validación de fuentes y escritura de config compartidas por
//! los catálogos de la biblioteca (MCPs, plugins y skills).
//!
//! La política de red vive en `catalog_http`; aquí solo se fija la descarga
//! JSON con timeout y tope de bytes, y la forma común del store de fuentes.

use std::collections::HashSet;
use std::fs;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::core::catalog_http::fetch_text;

pub const MAX_SOURCES: usize = 50;
pub const MAX_SOURCE_NAME: usize = 120;
pub const MAX_SOURCE_BYTES: u64 = 1024 * 1024;
pub const FETCH_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Serialize, Deserialize)]
pub struct SourceStore<T> {
    pub version: u32,
    pub sources: Vec<T>,
}

#[derive(Serialize)]
struct StoreRef<'a, T: Serialize> {
    version: u32,
    sources: &'a [T],
}

pub fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Id de fuente seguro como nombre de fichero y clave del catálogo.
pub fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && !id.starts_with('.')
        && id != "."
        && id != ".."
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

pub fn validate_source_name(name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_SOURCE_NAME {
        return Err(format!(
            "El nombre de la fuente debe tener entre 1 y {MAX_SOURCE_NAME} caracteres."
        ));
    }
    Ok(())
}

/// Valida una lista de fuentes: tope de cantidad, ids únicos y una clave única
/// por elemento (`None` cuenta como fuente integrada, de la que solo puede
/// haber una). El catálogo concreto decide la clave y el mensaje de duplicado.
pub fn validate_source_list<T, K: Eq + Hash>(
    sources: &[T],
    validate: impl Fn(&T) -> Result<(), String>,
    id: impl Fn(&T) -> String,
    unique_key: impl Fn(&T) -> Option<K>,
    duplicate_error: impl Fn(&T) -> String,
) -> Result<(), String> {
    if sources.len() > MAX_SOURCES {
        return Err(format!(
            "El catálogo admite como máximo {MAX_SOURCES} fuentes."
        ));
    }
    let mut ids = HashSet::new();
    let mut keys = HashSet::new();
    let mut built_in = 0usize;
    for source in sources {
        validate(source)?;
        let source_id = id(source);
        if !ids.insert(source_id.clone()) {
            return Err(format!("Hay dos fuentes con el id «{source_id}»."));
        }
        match unique_key(source) {
            None => built_in += 1,
            Some(key) => {
                if !keys.insert(key) {
                    return Err(duplicate_error(source));
                }
            }
        }
    }
    if built_in > 1 {
        return Err("Solo puede haber una fuente integrada.".into());
    }
    Ok(())
}

/// Lee el store si existe; `Ok(None)` si aún no se ha creado.
pub fn load_store<T: DeserializeOwned>(
    data_dir: &Path,
    file: &str,
    label: &str,
) -> Result<Option<SourceStore<T>>, String> {
    let path = data_dir.join(file);
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
    let store: SourceStore<T> = serde_json::from_str(&raw)
        .map_err(|error| format!("El catálogo de {label} no es válido: {error}"))?;
    Ok(Some(store))
}

pub fn write_store<T: Serialize>(
    data_dir: &Path,
    file: &str,
    version: u32,
    sources: &[T],
) -> Result<(), String> {
    let store = StoreRef { version, sources };
    crate::core::store::write_json(data_dir, file, &store)
}

/// Descarga el JSON de una fuente con la política SSRF de `catalog_http`.
pub async fn fetch_catalog_json(url: &str) -> Result<String, String> {
    fetch_text(url, "application/json", MAX_SOURCE_BYTES, FETCH_TIMEOUT).await
}

/// Recorta texto largo para descripciones o mensajes de error.
pub fn truncate(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        return value.to_string();
    }
    value.chars().take(limit).collect::<String>() + "…"
}

pub fn config_path_for_write() -> PathBuf {
    crate::core::config::global_config_path()
        .unwrap_or_else(|| crate::core::config::global_config_dir().join("opencode.json"))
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

/// Carga un config global, aplica `merge` y, si hubo cambios, lo reescribe de
/// forma atómica. Si el fichero existía guarda `<ruta>.bak` y avisa cuando era
/// JSONC porque se pierden comentarios y formato original.
pub fn install_into_config<R>(
    path: &Path,
    merge: impl FnOnce(&mut Value) -> Result<(Vec<R>, bool), String>,
) -> Result<(Vec<R>, Option<String>), String> {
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

    let (results, changed) = merge(&mut global)?;
    if !changed {
        return Ok((results, None));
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
    Ok((results, notice))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valida_lista_de_fuentes_con_ids_y_claves_unicas() {
        let valid = validate_source_list(
            &["a", "b"],
            |_| Ok(()),
            |item| (*item).to_string(),
            |item| Some((*item).to_string()),
            |_| "duplicada".into(),
        );
        assert!(valid.is_ok());

        let duplicate_id = validate_source_list(
            &["a", "a"],
            |_| Ok(()),
            |item| (*item).to_string(),
            |_| Some(0),
            |_| "duplicada".into(),
        );
        assert!(duplicate_id.unwrap_err().contains("Hay dos fuentes"));

        let duplicate_key = validate_source_list(
            &["a", "b"],
            |_| Ok(()),
            |item| (*item).to_string(),
            |_| Some(0),
            |_| "clave repetida".into(),
        );
        assert_eq!(duplicate_key.unwrap_err(), "clave repetida");

        let bad_name = validate_source_name("   ");
        assert!(bad_name.unwrap_err().contains("El nombre de la fuente"));
    }

    #[test]
    fn trunca_texto_largo_solo_si_hace_falta() {
        assert_eq!(truncate("hola", 4), "hola");
        assert_eq!(truncate("hola mundo", 4), "hola…");
    }

    #[tokio::test]
    async fn descarga_json_rechaza_loopback_antes_de_conectar() {
        let error = fetch_catalog_json("http://127.0.0.1:9/catalogo.json")
            .await
            .unwrap_err();
        assert!(error.contains("no es una IP pública"), "{error}");
    }

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-catalog-store-{label}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn store_roundtrip_y_lectura_ausente() {
        let dir = temp_dir("roundtrip");
        assert!(load_store::<String>(&dir, "sources.json", "prueba")
            .unwrap()
            .is_none());

        write_store(&dir, "sources.json", 1, &["uno".to_string()]).unwrap();
        let loaded = load_store::<String>(&dir, "sources.json", "prueba")
            .unwrap()
            .unwrap();
        assert_eq!(loaded.version, 1);
        assert_eq!(loaded.sources, vec!["uno".to_string()]);

        fs::write(dir.join("sources.json"), "{no es json").unwrap();
        let error = load_store::<String>(&dir, "sources.json", "prueba").unwrap_err();
        assert!(error.contains("no es válido"), "{error}");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn install_into_config_escribe_y_hace_backup_solo_si_cambia() {
        let dir = temp_dir("install");
        let path = dir.join("opencode.jsonc");
        fs::write(&path, "// comentario\n{\"mcp\": {}}").unwrap();

        let (results, notice) = install_into_config(&path, |global| {
            global["mcp"]["nuevo"] = json!({ "command": ["x"] });
            Ok((vec!["nuevo"], true))
        })
        .unwrap();
        assert_eq!(results, vec!["nuevo"]);
        assert!(notice.unwrap().contains("comentarios"));
        assert!(path.with_file_name("opencode.jsonc.bak").exists());
        let written: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(written["mcp"]["nuevo"].is_object());

        let (results, notice) = install_into_config(&path, |_global| Ok((vec!["nada"], false))).unwrap();
        assert_eq!(results, vec!["nada"]);
        assert!(notice.is_none());
        fs::remove_dir_all(dir).ok();
    }
}
