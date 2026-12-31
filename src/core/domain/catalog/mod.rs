//! Catálogos de MCPs, plugins y skills, portados de
//! `OpenConfApp/src/domain/catalog` y sus casos de uso.
//!
//! Reutiliza los tipos y validadores de `core::{mcp,plugin,skill}_catalog` y
//! `core::catalog_store`; aquí viven las operaciones puras de presentación y
//! los casos de uso con puertos (gateways) para poder probarlos sin disco ni red.

pub mod mcp;
pub mod plugin;
pub mod skill;
pub mod usecases;

use std::collections::HashSet;

use crate::core::domain::shared::slugify;

pub(crate) fn unique_slug_with_suffix<I, S>(base: &str, existing_ids: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let used: HashSet<String> = existing_ids
        .into_iter()
        .map(|id| id.as_ref().to_string())
        .collect();
    if !used.contains(base) {
        return base.to_string();
    }
    let mut suffix = 2u64;
    loop {
        let candidate = format!("{base}-{suffix}");
        if !used.contains(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

pub(crate) fn unique_id_from_url<I, S>(url: &str, existing_ids: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let stripped = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .or_else(|| {
            let lower = url.to_ascii_lowercase();
            if lower.starts_with("https://") {
                Some(&url[8..])
            } else if lower.starts_with("http://") {
                Some(&url[7..])
            } else {
                None
            }
        })
        .unwrap_or(url);
    let slug = slugify(stripped);
    let base = if slug.is_empty() {
        "fuente".to_string()
    } else {
        slug
    };
    unique_slug_with_suffix(&base, existing_ids)
}

pub use mcp::{
    DEFAULT_MCP_CATALOG_SOURCE_ID, McpCatalogDraft, apply_mcp_catalog_token,
    build_mcp_catalog_source, installed_mcp_catalog_ids, mcp_catalog_auth_label,
    mcp_catalog_entry_endpoint, mcp_catalog_install_label, missing_mcp_catalog_token,
    normalize_mcp_catalog_source_url, normalize_mcp_server_name, parse_mcp_catalog_file,
    search_mcp_catalog_entries, unique_mcp_catalog_source_id, validate_mcp_catalog_config,
};
pub use plugin::{
    DEFAULT_PLUGIN_CATALOG_SOURCE_ID, PluginCatalogDraft, build_plugin_catalog_source,
    installed_plugin_catalog_ids, normalize_plugin_catalog_id, normalize_plugin_catalog_source_url,
    normalize_plugin_package_spec, parse_plugin_catalog_file, plugin_catalog_install_label,
    search_plugin_catalog_entries, unique_plugin_catalog_source_id,
};
pub use skill::{
    SkillCatalogDraft, build_catalog_source, catalog_github_url, catalog_install_label,
    installed_catalog_skill_ids, normalize_catalog_repo, normalize_catalog_subpath,
    search_catalog_skills, unique_catalog_source_id,
};
pub use usecases::{
    AddMcpCatalogSourceResult, AddPluginCatalogSourceResult, AddSkillCatalogSourceResult,
    McpCatalogGateway, PluginCatalogGateway, SkillCatalogGateway, add_mcp_catalog_source,
    add_mcp_catalog_source_at, add_plugin_catalog_source, add_plugin_catalog_source_at,
    add_skill_catalog_source, add_skill_catalog_source_at, install_catalog_mcps,
    install_catalog_plugins, install_catalog_skills, remove_mcp_catalog_source,
    remove_plugin_catalog_source, remove_skill_catalog_source, restore_default_mcp_catalog_sources,
    restore_default_plugin_catalog_sources, restore_default_skill_catalog_sources,
    scan_mcp_catalog_source, scan_plugin_catalog_source, scan_skill_catalog_source,
};
