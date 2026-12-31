//! Catálogo de MCPs: utilidades puras portadas de `catalog/mcpCatalog.ts`.
//!
//! La validación de entradas y configs se reutiliza de `core::mcp_catalog`;
//! aquí viven los helpers de fuentes, búsqueda, tokens y etiquetas.

use std::collections::HashSet;

use serde_json::Value;

use crate::core::catalog_http::{normalize_url, parse_url};
use crate::core::domain::catalog::unique_id_from_url;
use crate::core::mcp_catalog::{
    McpCatalogAuth, McpCatalogEntry, McpCatalogSource, McpInstallResult,
};

/// Id de la fuente integrada; su `url` es `None`.
pub const DEFAULT_MCP_CATALOG_SOURCE_ID: &str = "default";

const MAX_SOURCE_NAME: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpCatalogDraft {
    pub name: String,
    pub url: String,
}

impl Default for McpCatalogDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            url: String::new(),
        }
    }
}

/// Nombre de servidor seguro para opencode y para la config fusionada.
pub fn normalize_mcp_server_name(raw: &str) -> Option<String> {
    crate::core::mcp_catalog::normalize_server_name(raw).ok()
}

/// URL de fuente http(s) normalizada; `None` si no es válida.
pub fn normalize_mcp_catalog_source_url(raw: &str) -> Option<String> {
    normalize_url(raw).ok()
}

/// La config debe ser un servidor remoto con URL http(s) o local con comando.
pub fn validate_mcp_catalog_config(config: &Value) -> Result<(), String> {
    crate::core::mcp_catalog::validate_config(config)
}

/// Valida el JSON de una fuente: `{ version: 1, mcps: [...] }`.
pub fn parse_mcp_catalog_file(raw: &Value) -> Result<Vec<McpCatalogEntry>, String> {
    crate::core::mcp_catalog::parse_catalog_value(raw)
}

/// Id estable de una fuente añadida, único dentro del catálogo.
pub fn unique_mcp_catalog_source_id<I, S>(url: &str, existing_ids: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    unique_id_from_url(url, existing_ids)
}

pub fn build_mcp_catalog_source(
    draft: &McpCatalogDraft,
    existing: &[McpCatalogSource],
    now_seconds: u64,
) -> Result<McpCatalogSource, String> {
    let url = normalize_mcp_catalog_source_url(&draft.url)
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
    Ok(McpCatalogSource {
        id: unique_mcp_catalog_source_id(&url, existing.iter().map(|source| source.id.as_str())),
        name,
        url: Some(url),
        added_at: now_seconds,
    })
}

/// URL remota o comando local, para mostrar en la lista y buscar.
pub fn mcp_catalog_entry_endpoint(entry: &McpCatalogEntry) -> String {
    let Some(config) = entry.config.as_object() else {
        return String::new();
    };
    if let Some(url) = config.get("url").and_then(Value::as_str) {
        return url.to_string();
    }
    if let Some(command) = config.get("command").and_then(Value::as_array) {
        return command
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" ");
    }
    String::new()
}

pub fn search_mcp_catalog_entries(
    entries: &[McpCatalogEntry],
    query: &str,
) -> Vec<McpCatalogEntry> {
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
                mcp_catalog_entry_endpoint(entry)
            )
            .to_lowercase();
            haystack.contains(&needle)
        })
        .cloned()
        .collect()
}

pub fn installed_mcp_catalog_ids(entries: &[McpCatalogEntry]) -> HashSet<String> {
    entries
        .iter()
        .filter(|entry| entry.installed)
        .map(|entry| entry.id.clone())
        .collect()
}

pub fn mcp_catalog_auth_label(auth: &McpCatalogAuth) -> String {
    match auth {
        McpCatalogAuth::None => "sin auth".into(),
        McpCatalogAuth::Token { header, .. } => format!("token · {header}"),
    }
}

/// Token obligatorio que falta para instalar la entrada.
pub fn missing_mcp_catalog_token(entry: &McpCatalogEntry, token: Option<&str>) -> bool {
    match &entry.auth {
        McpCatalogAuth::Token { optional, .. } if !*optional => {
            token.map(str::trim).unwrap_or_default().is_empty()
        }
        _ => false,
    }
}

/// Copia la config de la entrada y, si hay token, lo añade al header indicado:
/// `headers[header] = prefix + token`. No muta la entrada.
pub fn apply_mcp_catalog_token(entry: &McpCatalogEntry, token: Option<&str>) -> Value {
    let mut config = entry.config.clone();
    let McpCatalogAuth::Token { header, prefix, .. } = &entry.auth else {
        return config;
    };
    let value = token.unwrap_or_default().trim();
    if value.is_empty() {
        return config;
    }
    let Some(root) = config.as_object_mut() else {
        return config;
    };
    let mut headers = root
        .get("headers")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    headers.insert(
        header.clone(),
        Value::String(format!("{}{value}", prefix.as_deref().unwrap_or_default())),
    );
    root.insert("headers".into(), Value::Object(headers));
    config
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
pub fn mcp_catalog_install_label(result: &McpInstallResult) -> &'static str {
    install_status_label(&result.status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn source(id: &str, name: &str, url: Option<&str>, added_at: u64) -> McpCatalogSource {
        McpCatalogSource {
            id: id.into(),
            name: name.into(),
            url: url.map(str::to_string),
            added_at,
        }
    }

    fn entry(overrides: impl FnOnce(&mut McpCatalogEntry)) -> McpCatalogEntry {
        let mut item = McpCatalogEntry {
            id: "deepwiki".into(),
            name: "DeepWiki".into(),
            description: "Pregunta sobre repos".into(),
            homepage: Some("https://deepwiki.com".into()),
            categories: vec!["documentación".into()],
            auth: McpCatalogAuth::None,
            config: json!({ "type": "remote", "url": "https://mcp.deepwiki.com/mcp" }),
            source_id: "default".into(),
            installed: false,
        };
        overrides(&mut item);
        item
    }

    #[test]
    fn acepta_nombres_de_servidor_seguros_y_rechaza_espacios_o_puntos() {
        assert_eq!(
            normalize_mcp_server_name(" context7 "),
            Some("context7".into())
        );
        assert_eq!(
            normalize_mcp_server_name("mi_mcp-2"),
            Some("mi_mcp-2".into())
        );
        assert_eq!(normalize_mcp_server_name("con espacio"), None);
        assert_eq!(normalize_mcp_server_name("a..b"), None);
        assert_eq!(normalize_mcp_server_name(&"x".repeat(65)), None);
        assert_eq!(normalize_mcp_server_name(""), None);
    }

    #[test]
    fn valida_remoto_con_http_y_local_con_comando_no_vacio() {
        assert!(
            validate_mcp_catalog_config(&json!({ "type": "remote", "url": "https://x.dev/mcp" }))
                .is_ok()
        );
        assert!(
            validate_mcp_catalog_config(&json!({ "type": "remote", "url": "file:///tmp/x" }))
                .is_err()
        );
        assert!(validate_mcp_catalog_config(&json!({ "type": "remote" })).is_err());
        assert!(
            validate_mcp_catalog_config(
                &json!({ "type": "local", "command": ["npx", "-y", "pkg"] })
            )
            .is_ok()
        );
        assert!(validate_mcp_catalog_config(&json!({ "type": "local", "command": [] })).is_err());
        assert!(
            validate_mcp_catalog_config(&json!({ "type": "local", "command": ["npx", " "] }))
                .is_err()
        );
        assert!(validate_mcp_catalog_config(&json!({ "type": "otro" })).is_err());
        assert!(validate_mcp_catalog_config(&json!(["no-object"])).is_err());
    }

    #[test]
    fn normaliza_urls_de_fuente_y_rechaza_esquemas_no_http() {
        assert_eq!(
            normalize_mcp_catalog_source_url(" https://example.com/c.json "),
            Some("https://example.com/c.json".into())
        );
        assert_eq!(
            normalize_mcp_catalog_source_url("ftp://example.com/c.json"),
            None
        );
        assert_eq!(normalize_mcp_catalog_source_url("no-es-una-url"), None);
        assert_eq!(
            normalize_mcp_catalog_source_url("https://example.com/a b.json"),
            None
        );
    }

    #[test]
    fn parsea_una_fuente_valida_con_auth_none_y_token() {
        let raw = json!({
            "version": 1,
            "mcps": [
                {
                    "id": "deepwiki",
                    "name": "DeepWiki",
                    "description": "Docs",
                    "homepage": "https://deepwiki.com",
                    "categories": ["github"],
                    "auth": { "type": "none" },
                    "config": { "type": "remote", "url": "https://mcp.deepwiki.com/mcp" }
                },
                {
                    "id": "context7",
                    "name": "Context7",
                    "auth": {
                        "type": "token",
                        "header": "Authorization",
                        "prefix": "Bearer ",
                        "optional": true,
                        "helpUrl": "https://context7.com/dashboard"
                    },
                    "config": { "type": "remote", "url": "https://mcp.context7.com/mcp" }
                }
            ]
        });
        let parsed = parse_mcp_catalog_file(&raw).expect("fuente válida");
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed[1].auth,
            McpCatalogAuth::Token {
                header: "Authorization".into(),
                prefix: Some("Bearer ".into()),
                optional: true,
                help_url: Some("https://context7.com/dashboard".into()),
            }
        );
    }

    #[test]
    fn normaliza_espacios_y_deduplica_categorias_al_parsear() {
        let raw = json!({
            "version": 1,
            "mcps": [{
                "id": " deepwiki ",
                "name": " DeepWiki ",
                "description": " Docs ",
                "categories": [" docs ", "docs", "otra"],
                "config": { "type": "remote", "url": "https://mcp.deepwiki.com/mcp" }
            }]
        });
        let parsed = parse_mcp_catalog_file(&raw).expect("fuente válida");
        assert_eq!(parsed[0].id, "deepwiki");
        assert_eq!(parsed[0].name, "DeepWiki");
        assert_eq!(parsed[0].description, "Docs");
        assert_eq!(parsed[0].categories, ["docs", "otra"]);
    }

    #[test]
    fn rechaza_version_distinta_duplicados_y_configs_invalidas() {
        assert!(parse_mcp_catalog_file(&json!({ "version": 2, "mcps": [] })).is_err());
        assert!(parse_mcp_catalog_file(&json!({ "version": 1 })).is_err());
        assert!(
            parse_mcp_catalog_file(&json!({
                "version": 1,
                "mcps": [
                    { "id": "a", "name": "A", "config": { "type": "remote", "url": "https://a.dev/mcp" } },
                    { "id": "a", "name": "B", "config": { "type": "remote", "url": "https://b.dev/mcp" } }
                ]
            }))
            .is_err()
        );
        assert!(
            parse_mcp_catalog_file(&json!({
                "version": 1,
                "mcps": [{ "id": "a", "name": "A", "config": { "type": "remote", "url": "ftp://a.dev/mcp" } }]
            }))
            .is_err()
        );
        assert!(
            parse_mcp_catalog_file(&json!({
                "version": 1,
                "mcps": [{ "id": "con espacio", "name": "A", "config": { "type": "remote", "url": "https://a.dev" } }]
            }))
            .is_err()
        );
        assert!(
            parse_mcp_catalog_file(&json!({
                "version": 1,
                "mcps": [{ "id": "a", "name": "A", "categories": ["ok", ""], "config": { "type": "remote", "url": "https://a.dev" } }]
            }))
            .is_err()
        );
        assert!(
            parse_mcp_catalog_file(&json!({
                "version": 1,
                "mcps": [{ "id": "a", "name": "A", "auth": { "type": "token", "header": "bad header" }, "config": { "type": "remote", "url": "https://a.dev" } }]
            }))
            .is_err()
        );
    }

    #[test]
    fn el_json_de_fuente_exige_coincidencia_exacta_de_version_uno() {
        assert!(parse_mcp_catalog_file(&Value::Null).is_err());
        assert!(parse_mcp_catalog_file(&json!({ "version": "1", "mcps": [] })).is_err());
        assert!(parse_mcp_catalog_file(&json!({ "mcps": [] })).is_err());
    }

    #[test]
    fn construye_la_fuente_con_url_normalizada_host_como_nombre_e_id_unico() {
        let built = build_mcp_catalog_source(
            &McpCatalogDraft {
                name: String::new(),
                url: " https://example.com/catalog.json ".into(),
            },
            &[source("default", "Catálogo integrado", None, 1)],
            42,
        )
        .expect("fuente válida");
        assert_eq!(
            built,
            McpCatalogSource {
                id: "example-com-catalog-json".into(),
                name: "example.com".into(),
                url: Some("https://example.com/catalog.json".into()),
                added_at: 42,
            }
        );
        assert_eq!(
            unique_mcp_catalog_source_id("https://x.dev/a.json", ["x-dev-a-json"]),
            "x-dev-a-json-2"
        );
    }

    #[test]
    fn rechaza_una_url_duplicada_o_invalida() {
        let added = source("otra", "Otra", Some("https://example.com/catalog.json"), 1);
        let duplicate = build_mcp_catalog_source(
            &McpCatalogDraft {
                name: "X".into(),
                url: "https://example.com/catalog.json".into(),
            },
            &[added],
            1,
        )
        .unwrap_err();
        assert!(duplicate.contains("ya está"));

        let invalid = build_mcp_catalog_source(
            &McpCatalogDraft {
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
    fn busca_por_nombre_descripcion_categoria_y_endpoint() {
        let items = vec![
            entry(|_| {}),
            entry(|item| {
                item.id = "playwright".into();
                item.name = "Playwright".into();
                item.description = "Navegador".into();
                item.categories = vec!["navegador".into()];
                item.config =
                    json!({ "type": "local", "command": ["npx", "-y", "@playwright/mcp@latest"] });
            }),
        ];
        assert_eq!(search_mcp_catalog_entries(&items, "deepwiki").len(), 1);
        assert_eq!(search_mcp_catalog_entries(&items, "navegador").len(), 1);
        assert_eq!(
            search_mcp_catalog_entries(&items, "mcp.deepwiki.com").len(),
            1
        );
        assert_eq!(search_mcp_catalog_entries(&items, "  ").len(), 2);
        assert_eq!(search_mcp_catalog_entries(&items, "nada").len(), 0);
    }

    #[test]
    fn detecta_instalados_y_describe_endpoint_auth_y_resultado() {
        let items = vec![
            entry(|item| item.installed = true),
            entry(|item| item.id = "otro".into()),
        ];
        let installed = installed_mcp_catalog_ids(&items);
        assert_eq!(installed.len(), 1);
        assert!(installed.contains("deepwiki"));
        assert_eq!(
            mcp_catalog_entry_endpoint(&entry(|_| {})),
            "https://mcp.deepwiki.com/mcp"
        );
        assert_eq!(
            mcp_catalog_entry_endpoint(&entry(|item| {
                item.config = json!({ "type": "local", "command": ["npx", "-y", "pkg", 1] });
            })),
            "npx -y pkg"
        );
        assert_eq!(mcp_catalog_auth_label(&McpCatalogAuth::None), "sin auth");
        assert_eq!(
            mcp_catalog_auth_label(&McpCatalogAuth::Token {
                header: "Authorization".into(),
                prefix: None,
                optional: false,
                help_url: None,
            }),
            "token · Authorization"
        );
        let label = |status: &str| {
            mcp_catalog_install_label(&McpInstallResult {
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

    #[test]
    fn aplica_el_token_al_header_sin_mutar_la_entrada() {
        let with_token = entry(|item| {
            item.id = "context7".into();
            item.auth = McpCatalogAuth::Token {
                header: "Authorization".into(),
                prefix: Some("Bearer ".into()),
                optional: false,
                help_url: None,
            };
        });
        let config = apply_mcp_catalog_token(&with_token, Some(" abc "));
        assert_eq!(
            config["headers"]["Authorization"],
            Value::String("Bearer abc".into())
        );
        assert!(with_token.config.get("headers").is_none());
    }

    #[test]
    fn conserva_headers_existentes_y_distingue_token_obligatorio_de_opcional() {
        let with_headers = entry(|item| {
            item.config = json!({
                "type": "remote",
                "url": "https://x.dev/mcp",
                "headers": { "X-Otra": "1" }
            });
            item.auth = McpCatalogAuth::Token {
                header: "Authorization".into(),
                prefix: Some("Token ".into()),
                optional: false,
                help_url: None,
            };
        });
        let config = apply_mcp_catalog_token(&with_headers, Some("abc"));
        assert_eq!(config["headers"]["X-Otra"], Value::String("1".into()));
        assert_eq!(
            config["headers"]["Authorization"],
            Value::String("Token abc".into())
        );

        let required = entry(|item| {
            item.auth = McpCatalogAuth::Token {
                header: "Authorization".into(),
                prefix: None,
                optional: false,
                help_url: None,
            };
        });
        assert!(missing_mcp_catalog_token(&required, Some("")));
        assert!(missing_mcp_catalog_token(&required, None));
        assert!(!missing_mcp_catalog_token(&required, Some("abc")));

        let optional = entry(|item| {
            item.auth = McpCatalogAuth::Token {
                header: "Authorization".into(),
                prefix: None,
                optional: true,
                help_url: None,
            };
        });
        assert!(!missing_mcp_catalog_token(&optional, Some("")));
        assert!(!missing_mcp_catalog_token(&entry(|_| {}), None));
    }
}
