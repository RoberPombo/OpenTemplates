//! Catálogo de plugins: utilidades puras portadas de `catalog/pluginCatalog.ts`.
//!
//! La validación de entradas se reutiliza de `core::plugin_catalog`; aquí
//! viven los helpers de fuentes, búsqueda y etiquetas.

use std::collections::HashSet;

use serde_json::Value;

use crate::core::catalog_http::{normalize_url, parse_url};
use crate::core::domain::catalog::unique_id_from_url;
use crate::core::plugin_catalog::{PluginCatalogEntry, PluginCatalogSource, PluginInstallResult};

/// Id de la fuente integrada; su `url` es `None`.
pub const DEFAULT_PLUGIN_CATALOG_SOURCE_ID: &str = "default";

const MAX_SOURCE_NAME: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCatalogDraft {
    pub name: String,
    pub url: String,
}

impl Default for PluginCatalogDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            url: String::new(),
        }
    }
}

/// Id de entrada seguro dentro del catálogo (no es el nombre del servidor).
pub fn normalize_plugin_catalog_id(raw: &str) -> Option<String> {
    crate::core::plugin_catalog::normalize_entry_id(raw).ok()
}

/// Un package spec no puede empezar por «-», llevar espacios/control ni pasar
/// de 300 caracteres. Se aceptan npm, scoped, versión y targets git.
pub fn normalize_plugin_package_spec(raw: &str) -> Option<String> {
    crate::core::plugin_catalog::normalize_package_spec(raw).ok()
}

/// URL de fuente http(s) normalizada; `None` si no es válida.
pub fn normalize_plugin_catalog_source_url(raw: &str) -> Option<String> {
    normalize_url(raw).ok()
}

/// Valida el JSON de una fuente: `{ version: 1, plugins: [...] }`.
pub fn parse_plugin_catalog_file(raw: &Value) -> Result<Vec<PluginCatalogEntry>, String> {
    crate::core::plugin_catalog::parse_catalog_value(raw)
}

pub fn unique_plugin_catalog_source_id<I, S>(url: &str, existing_ids: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    unique_id_from_url(url, existing_ids)
}

pub fn build_plugin_catalog_source(
    draft: &PluginCatalogDraft,
    existing: &[PluginCatalogSource],
    now_seconds: u64,
) -> Result<PluginCatalogSource, String> {
    let url = normalize_plugin_catalog_source_url(&draft.url)
        .ok_or("La fuente debe ser una URL http(s) válida con un JSON de catálogo.")?;
    if let Some(duplicate) = existing.iter().find(|source| {
        source
            .url
            .as_deref()
            .is_some_and(|current| current.eq_ignore_ascii_case(&url))
    }) {
        return Err(format!(
            "Esa URL ya está en el catálogo como «{}».",
            duplicate.name
        ));
    }
    let parsed = parse_url(&url)?;
    let fallback = parsed.host_str().unwrap_or_default();
    let raw_name = draft.name.trim();
    let source_name = if raw_name.is_empty() {
        fallback
    } else {
        raw_name
    };
    let name: String = source_name.chars().take(MAX_SOURCE_NAME).collect();
    if name.is_empty() {
        return Err("La fuente necesita un nombre.".into());
    }
    Ok(PluginCatalogSource {
        id: unique_plugin_catalog_source_id(&url, existing.iter().map(|source| source.id.as_str())),
        name,
        url: Some(url),
        added_at: now_seconds,
    })
}

pub fn search_plugin_catalog_entries(
    entries: &[PluginCatalogEntry],
    query: &str,
) -> Vec<PluginCatalogEntry> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return entries.to_vec();
    }
    entries
        .iter()
        .filter(|entry| {
            let haystack = format!(
                "{} {} {} {} {}",
                entry.id,
                entry.name,
                entry.description,
                entry.categories.join(" "),
                entry.package_spec
            )
            .to_lowercase();
            haystack.contains(&needle)
        })
        .cloned()
        .collect()
}

pub fn installed_plugin_catalog_ids(entries: &[PluginCatalogEntry]) -> HashSet<String> {
    entries
        .iter()
        .filter(|entry| entry.installed)
        .map(|entry| entry.id.clone())
        .collect()
}

fn install_status_label(status: &str) -> &'static str {
    match status {
        "installed" => "instalado",
        "overwritten" => "sobrescrito",
        "skipped" => "omitido",
        _ => "error",
    }
}

/// Etiqueta corta para el resultado de una instalación.
pub fn plugin_catalog_install_label(result: &PluginInstallResult) -> &'static str {
    install_status_label(&result.status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn source(id: &str, name: &str, url: Option<&str>, added_at: u64) -> PluginCatalogSource {
        PluginCatalogSource {
            id: id.into(),
            name: name.into(),
            url: url.map(str::to_string),
            added_at,
        }
    }

    fn entry(overrides: impl FnOnce(&mut PluginCatalogEntry)) -> PluginCatalogEntry {
        let mut item = PluginCatalogEntry {
            id: "notify".into(),
            name: "Notify".into(),
            description: "Avisos del sistema".into(),
            package_spec: "opencode-notify".into(),
            homepage: Some("https://www.npmjs.com/package/opencode-notify".into()),
            categories: vec!["notificaciones".into()],
            source_id: "default".into(),
            installed: false,
        };
        overrides(&mut item);
        item
    }

    #[test]
    fn acepta_ids_seguros_y_rechaza_espacios() {
        assert_eq!(
            normalize_plugin_catalog_id(" helicone-session "),
            Some("helicone-session".into())
        );
        assert_eq!(
            normalize_plugin_catalog_id("mi_plugin-2"),
            Some("mi_plugin-2".into())
        );
        assert_eq!(normalize_plugin_catalog_id("con espacio"), None);
        assert_eq!(normalize_plugin_catalog_id("a/b"), None);
        assert_eq!(normalize_plugin_catalog_id(&"x".repeat(81)), None);
    }

    #[test]
    fn acepta_npm_scoped_version_y_git_y_rechaza_flags_y_espacios() {
        assert_eq!(
            normalize_plugin_package_spec("opencode-notify"),
            Some("opencode-notify".into())
        );
        assert_eq!(
            normalize_plugin_package_spec("@scope/opencode-plugin@1.2.3"),
            Some("@scope/opencode-plugin@1.2.3".into())
        );
        assert_eq!(
            normalize_plugin_package_spec("github:owner/repo#main"),
            Some("github:owner/repo#main".into())
        );
        assert_eq!(normalize_plugin_package_spec("-oops"), None);
        assert_eq!(normalize_plugin_package_spec("con espacio"), None);
        assert_eq!(normalize_plugin_package_spec(&"x".repeat(301)), None);
        assert_eq!(normalize_plugin_package_spec("---"), None);
        assert_eq!(normalize_plugin_package_spec(""), None);
    }

    #[test]
    fn normaliza_urls_de_fuente_y_rechaza_esquemas_no_http() {
        assert_eq!(
            normalize_plugin_catalog_source_url(" https://example.com/p.json "),
            Some("https://example.com/p.json".into())
        );
        assert_eq!(
            normalize_plugin_catalog_source_url("ftp://example.com/p.json"),
            None
        );
        assert_eq!(normalize_plugin_catalog_source_url("no-es-url"), None);
    }

    #[test]
    fn parsea_una_fuente_valida() {
        let parsed = parse_plugin_catalog_file(&json!({
            "version": 1,
            "plugins": [
                {
                    "id": "notify",
                    "name": "Notify",
                    "description": "Avisos",
                    "package": "opencode-notify",
                    "homepage": "https://www.npmjs.com/package/opencode-notify",
                    "categories": ["notificaciones"]
                },
                {
                    "id": "wakatime",
                    "name": "WakaTime",
                    "package": "opencode-wakatime"
                }
            ]
        }))
        .expect("fuente válida");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].package_spec, "opencode-notify");
        assert!(parsed[1].categories.is_empty());
    }

    #[test]
    fn rechaza_version_distinta_ids_o_packages_duplicados_y_package_invalido() {
        assert!(parse_plugin_catalog_file(&json!({ "version": 2, "plugins": [] })).is_err());
        assert!(parse_plugin_catalog_file(&json!({ "version": 1 })).is_err());
        assert!(
            parse_plugin_catalog_file(&json!({
                "version": 1,
                "plugins": [
                    { "id": "a", "name": "A", "package": "opencode-a" },
                    { "id": "a", "name": "B", "package": "opencode-b" }
                ]
            }))
            .is_err()
        );
        assert!(
            parse_plugin_catalog_file(&json!({
                "version": 1,
                "plugins": [
                    { "id": "a", "name": "A", "package": "opencode-a" },
                    { "id": "b", "name": "B", "package": "opencode-a" }
                ]
            }))
            .is_err()
        );
        assert!(
            parse_plugin_catalog_file(&json!({
                "version": 1,
                "plugins": [{ "id": "a", "name": "A", "package": "-oops" }]
            }))
            .is_err()
        );
        assert!(parse_plugin_catalog_file(&Value::Null).is_err());
    }

    #[test]
    fn construye_la_fuente_con_url_normalizada_host_como_nombre_e_id_unico() {
        let built = build_plugin_catalog_source(
            &PluginCatalogDraft {
                name: String::new(),
                url: " https://example.com/plugins.json ".into(),
            },
            &[source("default", "Catálogo integrado", None, 1)],
            42,
        )
        .expect("fuente válida");
        assert_eq!(
            built,
            PluginCatalogSource {
                id: "example-com-plugins-json".into(),
                name: "example.com".into(),
                url: Some("https://example.com/plugins.json".into()),
                added_at: 42,
            }
        );
        assert_eq!(
            unique_plugin_catalog_source_id("https://x.dev/a.json", ["x-dev-a-json"]),
            "x-dev-a-json-2"
        );
    }

    #[test]
    fn rechaza_una_url_duplicada_o_invalida() {
        let added = source("otra", "Otra", Some("https://example.com/plugins.json"), 1);
        let duplicate = build_plugin_catalog_source(
            &PluginCatalogDraft {
                name: "X".into(),
                url: "https://example.com/plugins.json".into(),
            },
            &[added],
            1,
        )
        .unwrap_err();
        assert!(duplicate.contains("ya está"));
        let invalid = build_plugin_catalog_source(
            &PluginCatalogDraft {
                name: "X".into(),
                url: "file:///tmp/x".into(),
            },
            &[],
            1,
        )
        .unwrap_err();
        assert!(invalid.contains("URL"));
    }

    #[test]
    fn busca_por_nombre_descripcion_categoria_y_package() {
        let items = vec![
            entry(|_| {}),
            entry(|item| {
                item.id = "wakatime".into();
                item.name = "WakaTime".into();
                item.description = "Tiempo".into();
                item.package_spec = "opencode-wakatime".into();
                item.categories = vec!["productividad".into()];
            }),
        ];
        assert_eq!(search_plugin_catalog_entries(&items, "notify").len(), 1);
        assert_eq!(
            search_plugin_catalog_entries(&items, "productividad").len(),
            1
        );
        assert_eq!(
            search_plugin_catalog_entries(&items, "opencode-wakatime").len(),
            1
        );
        assert_eq!(search_plugin_catalog_entries(&items, "  ").len(), 2);
    }

    #[test]
    fn detecta_instalados_y_etiqueta_los_resultados() {
        let items = vec![
            entry(|item| item.installed = true),
            entry(|item| item.id = "otro".into()),
        ];
        let installed = installed_plugin_catalog_ids(&items);
        assert_eq!(installed.len(), 1);
        assert!(installed.contains("notify"));
        let label = |status: &str| {
            plugin_catalog_install_label(&PluginInstallResult {
                id: "a".into(),
                status: status.into(),
                message: None,
            })
        };
        assert_eq!(label("installed"), "instalado");
        assert_eq!(label("overwritten"), "sobrescrito");
        assert_eq!(label("skipped"), "omitido");
        assert_eq!(label("error"), "error");
    }
}
