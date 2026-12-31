//! Casos de uso de catálogos, portados de `OpenConfApp/src/domain/usecases`:
//! alta/baja de fuentes, restauración de defaults, escaneo e instalación.
//!
//! Los gateways TS se modelan como traits síncronos; las pruebas usan dobles en
//! memoria y el adaptador real son los módulos de `core::{mcp,plugin,skill}_catalog`.

use std::collections::{HashMap, HashSet};

use crate::core::domain::catalog::mcp::{
    McpCatalogDraft, build_mcp_catalog_source, missing_mcp_catalog_token,
};
use crate::core::domain::catalog::plugin::{PluginCatalogDraft, build_plugin_catalog_source};
use crate::core::domain::catalog::skill::{
    SkillCatalogDraft, build_catalog_source, normalize_catalog_subpath,
};
use crate::core::mcp_catalog::{McpCatalogEntry, McpCatalogInstallOutcome, McpCatalogSource};
use crate::core::plugin_catalog::{
    PluginCatalogEntry, PluginCatalogInstallOutcome, PluginCatalogSource,
};
use crate::core::skill_catalog::{CatalogInstallResult, CatalogSkill, SkillCatalogSource};

pub trait McpCatalogGateway {
    fn save(&mut self, sources: Vec<McpCatalogSource>) -> Result<Vec<McpCatalogSource>, String>;
    fn restore_defaults(&mut self) -> Result<Vec<McpCatalogSource>, String>;
    fn scan(&mut self, source: &McpCatalogSource) -> Result<Vec<McpCatalogEntry>, String>;
    fn install(
        &mut self,
        entries: &[McpCatalogEntry],
        policy: &str,
        tokens: &HashMap<String, String>,
    ) -> Result<McpCatalogInstallOutcome, String>;
}

pub trait PluginCatalogGateway {
    fn save(
        &mut self,
        sources: Vec<PluginCatalogSource>,
    ) -> Result<Vec<PluginCatalogSource>, String>;
    fn restore_defaults(&mut self) -> Result<Vec<PluginCatalogSource>, String>;
    fn scan(&mut self, source: &PluginCatalogSource) -> Result<Vec<PluginCatalogEntry>, String>;
    fn install(
        &mut self,
        entries: &[PluginCatalogEntry],
        policy: &str,
    ) -> Result<PluginCatalogInstallOutcome, String>;
}

pub trait SkillCatalogGateway {
    fn save(&mut self, sources: Vec<SkillCatalogSource>)
    -> Result<Vec<SkillCatalogSource>, String>;
    fn restore_defaults(&mut self) -> Result<Vec<SkillCatalogSource>, String>;
    fn scan(&mut self, source: &SkillCatalogSource) -> Result<Vec<CatalogSkill>, String>;
    fn install(
        &mut self,
        source: &SkillCatalogSource,
        subpaths: &[String],
        policy: &str,
    ) -> Result<Vec<CatalogInstallResult>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddMcpCatalogSourceResult {
    pub source: McpCatalogSource,
    pub sources: Vec<McpCatalogSource>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddPluginCatalogSourceResult {
    pub source: PluginCatalogSource,
    pub sources: Vec<PluginCatalogSource>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddSkillCatalogSourceResult {
    pub source: SkillCatalogSource,
    pub sources: Vec<SkillCatalogSource>,
}

// ---------------------------------------------------------------------------
// MCPs
// ---------------------------------------------------------------------------

pub fn add_mcp_catalog_source<G: McpCatalogGateway>(
    gateway: &mut G,
    current: &[McpCatalogSource],
    draft: &McpCatalogDraft,
) -> Result<AddMcpCatalogSourceResult, String> {
    add_mcp_catalog_source_at(
        gateway,
        current,
        draft,
        crate::core::catalog_store::now_seconds(),
    )
}

pub fn add_mcp_catalog_source_at<G: McpCatalogGateway>(
    gateway: &mut G,
    current: &[McpCatalogSource],
    draft: &McpCatalogDraft,
    now_seconds: u64,
) -> Result<AddMcpCatalogSourceResult, String> {
    let source = build_mcp_catalog_source(draft, current, now_seconds)?;
    let mut next = current.to_vec();
    next.push(source.clone());
    let sources = gateway.save(next)?;
    Ok(AddMcpCatalogSourceResult { source, sources })
}

pub fn remove_mcp_catalog_source<G: McpCatalogGateway>(
    gateway: &mut G,
    current: Vec<McpCatalogSource>,
    source_id: &str,
) -> Result<Vec<McpCatalogSource>, String> {
    let next: Vec<McpCatalogSource> = current
        .iter()
        .filter(|source| source.id != source_id)
        .cloned()
        .collect();
    if next.len() == current.len() {
        return Ok(current);
    }
    gateway.save(next)
}

pub fn restore_default_mcp_catalog_sources<G: McpCatalogGateway>(
    gateway: &mut G,
) -> Result<Vec<McpCatalogSource>, String> {
    gateway.restore_defaults()
}

pub fn scan_mcp_catalog_source<G: McpCatalogGateway>(
    gateway: &mut G,
    source: &McpCatalogSource,
) -> Result<Vec<McpCatalogEntry>, String> {
    gateway.scan(source)
}

pub fn install_catalog_mcps<G: McpCatalogGateway>(
    gateway: &mut G,
    entries: &[McpCatalogEntry],
    policy: &str,
    tokens: &HashMap<String, String>,
) -> Result<McpCatalogInstallOutcome, String> {
    if entries.is_empty() {
        return Ok(McpCatalogInstallOutcome {
            results: Vec::new(),
            notice: None,
        });
    }
    let mut seen = HashSet::new();
    let unique: Vec<McpCatalogEntry> = entries
        .iter()
        .filter(|entry| seen.insert(entry.id.clone()))
        .cloned()
        .collect();
    let missing: Vec<&McpCatalogEntry> = unique
        .iter()
        .filter(|entry| missing_mcp_catalog_token(entry, tokens.get(&entry.id).map(String::as_str)))
        .collect();
    if !missing.is_empty() {
        let names = missing
            .iter()
            .map(|entry| format!("«{}»", entry.name))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!("Falta el token de {names}."));
    }
    gateway.install(&unique, policy, tokens)
}

// ---------------------------------------------------------------------------
// Plugins
// ---------------------------------------------------------------------------

pub fn add_plugin_catalog_source<G: PluginCatalogGateway>(
    gateway: &mut G,
    current: &[PluginCatalogSource],
    draft: &PluginCatalogDraft,
) -> Result<AddPluginCatalogSourceResult, String> {
    add_plugin_catalog_source_at(
        gateway,
        current,
        draft,
        crate::core::catalog_store::now_seconds(),
    )
}

pub fn add_plugin_catalog_source_at<G: PluginCatalogGateway>(
    gateway: &mut G,
    current: &[PluginCatalogSource],
    draft: &PluginCatalogDraft,
    now_seconds: u64,
) -> Result<AddPluginCatalogSourceResult, String> {
    let source = build_plugin_catalog_source(draft, current, now_seconds)?;
    let mut next = current.to_vec();
    next.push(source.clone());
    let sources = gateway.save(next)?;
    Ok(AddPluginCatalogSourceResult { source, sources })
}

pub fn remove_plugin_catalog_source<G: PluginCatalogGateway>(
    gateway: &mut G,
    current: Vec<PluginCatalogSource>,
    source_id: &str,
) -> Result<Vec<PluginCatalogSource>, String> {
    let next: Vec<PluginCatalogSource> = current
        .iter()
        .filter(|source| source.id != source_id)
        .cloned()
        .collect();
    if next.len() == current.len() {
        return Ok(current);
    }
    gateway.save(next)
}

pub fn restore_default_plugin_catalog_sources<G: PluginCatalogGateway>(
    gateway: &mut G,
) -> Result<Vec<PluginCatalogSource>, String> {
    gateway.restore_defaults()
}

pub fn scan_plugin_catalog_source<G: PluginCatalogGateway>(
    gateway: &mut G,
    source: &PluginCatalogSource,
) -> Result<Vec<PluginCatalogEntry>, String> {
    gateway.scan(source)
}

pub fn install_catalog_plugins<G: PluginCatalogGateway>(
    gateway: &mut G,
    entries: &[PluginCatalogEntry],
    policy: &str,
) -> Result<PluginCatalogInstallOutcome, String> {
    if entries.is_empty() {
        return Ok(PluginCatalogInstallOutcome {
            results: Vec::new(),
            notice: None,
        });
    }
    let mut seen = HashSet::new();
    let unique: Vec<PluginCatalogEntry> = entries
        .iter()
        .filter(|entry| seen.insert(entry.package_spec.clone()))
        .cloned()
        .collect();
    gateway.install(&unique, policy)
}

// ---------------------------------------------------------------------------
// Skills
// ---------------------------------------------------------------------------

pub fn add_skill_catalog_source<G: SkillCatalogGateway>(
    gateway: &mut G,
    current: &[SkillCatalogSource],
    draft: &SkillCatalogDraft,
) -> Result<AddSkillCatalogSourceResult, String> {
    add_skill_catalog_source_at(
        gateway,
        current,
        draft,
        crate::core::catalog_store::now_seconds(),
    )
}

pub fn add_skill_catalog_source_at<G: SkillCatalogGateway>(
    gateway: &mut G,
    current: &[SkillCatalogSource],
    draft: &SkillCatalogDraft,
    now_seconds: u64,
) -> Result<AddSkillCatalogSourceResult, String> {
    let source = build_catalog_source(draft, current, now_seconds)?;
    let mut next = current.to_vec();
    next.push(source.clone());
    let sources = gateway.save(next)?;
    Ok(AddSkillCatalogSourceResult { source, sources })
}

pub fn remove_skill_catalog_source<G: SkillCatalogGateway>(
    gateway: &mut G,
    current: Vec<SkillCatalogSource>,
    source_id: &str,
) -> Result<Vec<SkillCatalogSource>, String> {
    let next: Vec<SkillCatalogSource> = current
        .iter()
        .filter(|source| source.id != source_id)
        .cloned()
        .collect();
    if next.len() == current.len() {
        return Ok(current);
    }
    gateway.save(next)
}

pub fn restore_default_skill_catalog_sources<G: SkillCatalogGateway>(
    gateway: &mut G,
) -> Result<Vec<SkillCatalogSource>, String> {
    gateway.restore_defaults()
}

pub fn scan_skill_catalog_source<G: SkillCatalogGateway>(
    gateway: &mut G,
    source: &SkillCatalogSource,
) -> Result<Vec<CatalogSkill>, String> {
    gateway.scan(source)
}

pub fn install_catalog_skills<G: SkillCatalogGateway>(
    gateway: &mut G,
    source: &SkillCatalogSource,
    subpaths: &[String],
    policy: &str,
) -> Result<Vec<CatalogInstallResult>, String> {
    let mut clean: Vec<String> = Vec::new();
    for raw in subpaths {
        let normalized = normalize_catalog_subpath(Some(raw))?;
        let Some(value) = normalized else {
            return Err("Falta la carpeta de la skill a instalar.".into());
        };
        if !clean.contains(&value) {
            clean.push(value);
        }
    }
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    gateway.install(source, &clean, policy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::mcp_catalog::{McpCatalogAuth, McpInstallResult};
    use crate::core::plugin_catalog::PluginInstallResult;
    use serde_json::json;

    fn mcp_source(id: &str, name: &str, url: Option<&str>) -> McpCatalogSource {
        McpCatalogSource {
            id: id.into(),
            name: name.into(),
            url: url.map(str::to_string),
            added_at: 1,
        }
    }

    fn mcp_entry(id: &str, name: &str) -> McpCatalogEntry {
        McpCatalogEntry {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            homepage: None,
            categories: Vec::new(),
            auth: McpCatalogAuth::None,
            config: json!({ "type": "remote", "url": "https://mcp.deepwiki.com/mcp" }),
            source_id: "default".into(),
            installed: false,
        }
    }

    #[derive(Default)]
    struct FakeMcpGateway {
        saved: Vec<Vec<McpCatalogSource>>,
        restore_calls: usize,
        restore_result: Vec<McpCatalogSource>,
        scan_result: Vec<McpCatalogEntry>,
        scan_calls: usize,
        install_result: McpCatalogInstallOutcome,
        install_calls: Vec<(Vec<McpCatalogEntry>, String, HashMap<String, String>)>,
    }

    impl FakeMcpGateway {
        fn new() -> Self {
            Self {
                restore_result: vec![mcp_source("default", "Catálogo integrado", None)],
                install_result: McpCatalogInstallOutcome {
                    results: vec![McpInstallResult {
                        id: "deepwiki".into(),
                        status: "installed".into(),
                        message: None,
                    }],
                    notice: None,
                },
                ..Self::default()
            }
        }
    }

    impl McpCatalogGateway for FakeMcpGateway {
        fn save(
            &mut self,
            sources: Vec<McpCatalogSource>,
        ) -> Result<Vec<McpCatalogSource>, String> {
            self.saved.push(sources.clone());
            Ok(sources)
        }

        fn restore_defaults(&mut self) -> Result<Vec<McpCatalogSource>, String> {
            self.restore_calls += 1;
            Ok(self.restore_result.clone())
        }

        fn scan(&mut self, _source: &McpCatalogSource) -> Result<Vec<McpCatalogEntry>, String> {
            self.scan_calls += 1;
            Ok(self.scan_result.clone())
        }

        fn install(
            &mut self,
            entries: &[McpCatalogEntry],
            policy: &str,
            tokens: &HashMap<String, String>,
        ) -> Result<McpCatalogInstallOutcome, String> {
            self.install_calls
                .push((entries.to_vec(), policy.to_string(), tokens.clone()));
            Ok(self.install_result.clone())
        }
    }

    #[test]
    fn add_mcp_valida_anade_y_persiste_la_lista_completa() {
        let mut gateway = FakeMcpGateway::new();
        let current = vec![mcp_source("default", "Catálogo integrado", None)];
        let result = add_mcp_catalog_source_at(
            &mut gateway,
            &current,
            &McpCatalogDraft {
                name: "Mía".into(),
                url: "https://example.com/mcp.json".into(),
            },
            42,
        )
        .expect("alta válida");
        assert_eq!(result.source.name, "Mía");
        assert_eq!(
            result.source.url.as_deref(),
            Some("https://example.com/mcp.json")
        );
        assert_eq!(result.source.added_at, 42);
        assert_eq!(result.sources.len(), 2);
        assert_eq!(gateway.saved, vec![result.sources.clone()]);
    }

    #[test]
    fn add_mcp_rechaza_duplicados_sin_guardar() {
        let mut gateway = FakeMcpGateway::new();
        let current = vec![mcp_source(
            "otra",
            "Otra",
            Some("https://example.com/mcp.json"),
        )];
        let error = add_mcp_catalog_source(
            &mut gateway,
            &current,
            &McpCatalogDraft {
                name: "Mía".into(),
                url: "https://example.com/mcp.json".into(),
            },
        )
        .unwrap_err();
        assert!(error.contains("ya está"));
        assert!(gateway.saved.is_empty());
    }

    #[test]
    fn remove_mcp_quita_solo_la_fuente_indicada_y_persiste() {
        let mut gateway = FakeMcpGateway::new();
        let current = vec![
            mcp_source("default", "Catálogo integrado", None),
            mcp_source("otra", "Otra", Some("https://x.dev/c.json")),
        ];
        let next = remove_mcp_catalog_source(&mut gateway, current, "otra").expect("baja");
        assert_eq!(
            next,
            vec![mcp_source("default", "Catálogo integrado", None)]
        );
        assert_eq!(gateway.saved, vec![next]);
    }

    #[test]
    fn remove_mcp_inexistente_no_persiste() {
        let mut gateway = FakeMcpGateway::new();
        let current = vec![mcp_source("default", "Catálogo integrado", None)];
        let next = remove_mcp_catalog_source(&mut gateway, current.clone(), "no-existe")
            .expect("sin cambios");
        assert_eq!(next, current);
        assert!(gateway.saved.is_empty());
    }

    #[test]
    fn restore_default_mcp_pide_la_integrada_y_la_guarda() {
        let mut gateway = FakeMcpGateway::new();
        let sources = restore_default_mcp_catalog_sources(&mut gateway).expect("restauración");
        assert_eq!(sources.len(), 1);
        assert_eq!(gateway.restore_calls, 1);
    }

    #[test]
    fn scan_mcp_delega_en_el_gateway() {
        let mut gateway = FakeMcpGateway::new();
        gateway.scan_result = vec![mcp_entry("deepwiki", "DeepWiki")];
        let source = mcp_source("default", "Catálogo integrado", None);
        let items = scan_mcp_catalog_source(&mut gateway, &source).expect("escaneo");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "deepwiki");
        assert_eq!(gateway.scan_calls, 1);
    }

    #[test]
    fn install_mcps_deduplica_y_aplica_la_politica_con_los_tokens() {
        let mut gateway = FakeMcpGateway::new();
        let entries = vec![
            mcp_entry("deepwiki", "DeepWiki"),
            mcp_entry("deepwiki", "DeepWiki"),
            mcp_entry("context7", "Context7"),
        ];
        let tokens = HashMap::from([("context7".to_string(), "abc".to_string())]);
        let result =
            install_catalog_mcps(&mut gateway, &entries, "overwrite", &tokens).expect("instala");
        assert_eq!(result.results[0].status, "installed");
        assert_eq!(gateway.install_calls.len(), 1);
        let (unique, policy, sent_tokens) = &gateway.install_calls[0];
        assert_eq!(unique.len(), 2);
        assert_eq!(unique[0].id, "deepwiki");
        assert_eq!(unique[1].id, "context7");
        assert_eq!(policy, "overwrite");
        assert_eq!(sent_tokens, &tokens);
    }

    #[test]
    fn install_mcps_bloquea_si_falta_un_token_obligatorio() {
        let mut gateway = FakeMcpGateway::new();
        let mut required = mcp_entry("context7", "Context7");
        required.auth = McpCatalogAuth::Token {
            header: "Authorization".into(),
            prefix: None,
            optional: false,
            help_url: None,
        };
        let error =
            install_catalog_mcps(&mut gateway, &[required], "skip", &HashMap::new()).unwrap_err();
        assert!(error.contains("Falta el token de «Context7»"));
        assert!(gateway.install_calls.is_empty());

        let mut other = mcp_entry("otro", "Otro");
        other.auth = McpCatalogAuth::Token {
            header: "Authorization".into(),
            prefix: None,
            optional: false,
            help_url: None,
        };
        let mut context7 = mcp_entry("context7", "Context7");
        context7.auth = McpCatalogAuth::Token {
            header: "Authorization".into(),
            prefix: None,
            optional: false,
            help_url: None,
        };
        let error = install_catalog_mcps(&mut gateway, &[context7, other], "skip", &HashMap::new())
            .unwrap_err();
        assert!(error.contains("«Context7», «Otro»"));
        assert!(gateway.install_calls.is_empty());
    }

    #[test]
    fn install_mcps_sin_seleccion_no_llama_al_gateway() {
        let mut gateway = FakeMcpGateway::new();
        let result =
            install_catalog_mcps(&mut gateway, &[], "skip", &HashMap::new()).expect("vacío");
        assert!(result.results.is_empty());
        assert!(result.notice.is_none());
        assert!(gateway.install_calls.is_empty());
    }

    fn plugin_source(id: &str, name: &str, url: Option<&str>) -> PluginCatalogSource {
        PluginCatalogSource {
            id: id.into(),
            name: name.into(),
            url: url.map(str::to_string),
            added_at: 1,
        }
    }

    fn plugin_entry(id: &str, package: &str) -> PluginCatalogEntry {
        PluginCatalogEntry {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            package_spec: package.into(),
            homepage: None,
            categories: Vec::new(),
            source_id: "default".into(),
            installed: false,
        }
    }

    #[derive(Default)]
    struct FakePluginGateway {
        saved: Vec<Vec<PluginCatalogSource>>,
        restore_calls: usize,
        restore_result: Vec<PluginCatalogSource>,
        scan_result: Vec<PluginCatalogEntry>,
        scan_calls: usize,
        install_result: PluginCatalogInstallOutcome,
        install_calls: Vec<(Vec<PluginCatalogEntry>, String)>,
    }

    impl FakePluginGateway {
        fn new() -> Self {
            Self {
                restore_result: vec![plugin_source("default", "Catálogo integrado", None)],
                install_result: PluginCatalogInstallOutcome {
                    results: vec![PluginInstallResult {
                        id: "notify".into(),
                        status: "installed".into(),
                        message: None,
                    }],
                    notice: None,
                },
                ..Self::default()
            }
        }
    }

    impl PluginCatalogGateway for FakePluginGateway {
        fn save(
            &mut self,
            sources: Vec<PluginCatalogSource>,
        ) -> Result<Vec<PluginCatalogSource>, String> {
            self.saved.push(sources.clone());
            Ok(sources)
        }

        fn restore_defaults(&mut self) -> Result<Vec<PluginCatalogSource>, String> {
            self.restore_calls += 1;
            Ok(self.restore_result.clone())
        }

        fn scan(
            &mut self,
            _source: &PluginCatalogSource,
        ) -> Result<Vec<PluginCatalogEntry>, String> {
            self.scan_calls += 1;
            Ok(self.scan_result.clone())
        }

        fn install(
            &mut self,
            entries: &[PluginCatalogEntry],
            policy: &str,
        ) -> Result<PluginCatalogInstallOutcome, String> {
            self.install_calls
                .push((entries.to_vec(), policy.to_string()));
            Ok(self.install_result.clone())
        }
    }

    #[test]
    fn add_plugin_valida_anade_y_persiste_la_lista_completa() {
        let mut gateway = FakePluginGateway::new();
        let current = vec![plugin_source("default", "Catálogo integrado", None)];
        let result = add_plugin_catalog_source_at(
            &mut gateway,
            &current,
            &PluginCatalogDraft {
                name: "Mía".into(),
                url: "https://example.com/plugins.json".into(),
            },
            7,
        )
        .expect("alta válida");
        assert_eq!(result.source.name, "Mía");
        assert_eq!(
            result.source.url.as_deref(),
            Some("https://example.com/plugins.json")
        );
        assert_eq!(result.source.added_at, 7);
        assert_eq!(result.sources.len(), 2);
        assert_eq!(gateway.saved, vec![result.sources.clone()]);
    }

    #[test]
    fn add_plugin_rechaza_duplicados_sin_guardar() {
        let mut gateway = FakePluginGateway::new();
        let current = vec![plugin_source(
            "otra",
            "Otra",
            Some("https://example.com/plugins.json"),
        )];
        let error = add_plugin_catalog_source(
            &mut gateway,
            &current,
            &PluginCatalogDraft {
                name: "Mía".into(),
                url: "https://example.com/plugins.json".into(),
            },
        )
        .unwrap_err();
        assert!(error.contains("ya está"));
        assert!(gateway.saved.is_empty());
    }

    #[test]
    fn remove_plugin_quita_solo_la_fuente_indicada_y_persiste() {
        let mut gateway = FakePluginGateway::new();
        let current = vec![
            plugin_source("default", "Catálogo integrado", None),
            plugin_source("otra", "Otra", Some("https://x.dev/p.json")),
        ];
        let next = remove_plugin_catalog_source(&mut gateway, current, "otra").expect("baja");
        assert_eq!(
            next,
            vec![plugin_source("default", "Catálogo integrado", None)]
        );
        assert_eq!(gateway.saved, vec![next]);
    }

    #[test]
    fn remove_plugin_inexistente_no_persiste() {
        let mut gateway = FakePluginGateway::new();
        let current = vec![plugin_source("default", "Catálogo integrado", None)];
        let next = remove_plugin_catalog_source(&mut gateway, current.clone(), "no-existe")
            .expect("sin cambios");
        assert_eq!(next, current);
        assert!(gateway.saved.is_empty());
    }

    #[test]
    fn restore_default_plugin_pide_la_integrada_y_la_guarda() {
        let mut gateway = FakePluginGateway::new();
        let sources = restore_default_plugin_catalog_sources(&mut gateway).expect("restauración");
        assert_eq!(sources.len(), 1);
        assert_eq!(gateway.restore_calls, 1);
    }

    #[test]
    fn scan_plugin_delega_en_el_gateway() {
        let mut gateway = FakePluginGateway::new();
        gateway.scan_result = vec![plugin_entry("notify", "opencode-notify")];
        let source = plugin_source("default", "Catálogo integrado", None);
        let items = scan_plugin_catalog_source(&mut gateway, &source).expect("escaneo");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "notify");
        assert_eq!(gateway.scan_calls, 1);
    }

    #[test]
    fn install_plugins_deduplica_por_package_y_aplica_la_politica() {
        let mut gateway = FakePluginGateway::new();
        let entries = vec![
            plugin_entry("notify", "opencode-notify"),
            plugin_entry("notify", "opencode-notify"),
            plugin_entry("wakatime", "opencode-wakatime"),
        ];
        let result = install_catalog_plugins(&mut gateway, &entries, "overwrite").expect("instala");
        assert_eq!(result.results[0].status, "installed");
        assert_eq!(gateway.install_calls.len(), 1);
        let (unique, policy) = &gateway.install_calls[0];
        assert_eq!(unique.len(), 2);
        assert_eq!(unique[0].package_spec, "opencode-notify");
        assert_eq!(unique[1].package_spec, "opencode-wakatime");
        assert_eq!(policy, "overwrite");
    }

    #[test]
    fn install_plugins_sin_seleccion_no_llama_al_gateway() {
        let mut gateway = FakePluginGateway::new();
        let result = install_catalog_plugins(&mut gateway, &[], "skip").expect("vacío");
        assert!(result.results.is_empty());
        assert!(result.notice.is_none());
        assert!(gateway.install_calls.is_empty());
    }

    fn skill_source(id: &str, name: &str, repo: &str) -> SkillCatalogSource {
        SkillCatalogSource {
            id: id.into(),
            name: name.into(),
            repo: repo.into(),
            subpath: None,
            added_at: 1,
        }
    }

    #[derive(Default)]
    struct FakeSkillGateway {
        saved: Vec<Vec<SkillCatalogSource>>,
        restore_calls: usize,
        restore_result: Vec<SkillCatalogSource>,
        scan_result: Vec<CatalogSkill>,
        scan_calls: usize,
        install_result: Vec<CatalogInstallResult>,
        install_calls: Vec<(SkillCatalogSource, Vec<String>, String)>,
    }

    impl FakeSkillGateway {
        fn new() -> Self {
            Self {
                restore_result: vec![skill_source("openai", "OpenAI Skills", "openai/skills")],
                ..Self::default()
            }
        }
    }

    impl SkillCatalogGateway for FakeSkillGateway {
        fn save(
            &mut self,
            sources: Vec<SkillCatalogSource>,
        ) -> Result<Vec<SkillCatalogSource>, String> {
            self.saved.push(sources.clone());
            Ok(sources)
        }

        fn restore_defaults(&mut self) -> Result<Vec<SkillCatalogSource>, String> {
            self.restore_calls += 1;
            Ok(self.restore_result.clone())
        }

        fn scan(&mut self, _source: &SkillCatalogSource) -> Result<Vec<CatalogSkill>, String> {
            self.scan_calls += 1;
            Ok(self.scan_result.clone())
        }

        fn install(
            &mut self,
            source: &SkillCatalogSource,
            subpaths: &[String],
            policy: &str,
        ) -> Result<Vec<CatalogInstallResult>, String> {
            self.install_calls
                .push((source.clone(), subpaths.to_vec(), policy.to_string()));
            Ok(self.install_result.clone())
        }
    }

    #[test]
    fn add_skill_valida_anade_y_persiste_la_lista_completa() {
        let mut gateway = FakeSkillGateway::new();
        let current = vec![skill_source("openai", "OpenAI Skills", "openai/skills")];
        let result = add_skill_catalog_source_at(
            &mut gateway,
            &current,
            &SkillCatalogDraft {
                name: "Mía".into(),
                repo: "yo/skills.git".into(),
                subpath: "mis-skills".into(),
            },
            9,
        )
        .expect("alta válida");
        assert_eq!(result.source.name, "Mía");
        assert_eq!(result.source.repo, "yo/skills");
        assert_eq!(result.source.subpath.as_deref(), Some("mis-skills"));
        assert_eq!(result.source.added_at, 9);
        assert_eq!(result.sources.len(), 2);
        assert_eq!(gateway.saved, vec![result.sources.clone()]);
    }

    #[test]
    fn remove_skill_quita_solo_la_fuente_indicada_y_persiste() {
        let mut gateway = FakeSkillGateway::new();
        let current = vec![
            skill_source("openai", "OpenAI Skills", "openai/skills"),
            skill_source("otra", "Otra", "yo/skills"),
        ];
        let next = remove_skill_catalog_source(&mut gateway, current, "otra").expect("baja");
        assert_eq!(
            next,
            vec![skill_source("openai", "OpenAI Skills", "openai/skills")]
        );
        assert_eq!(gateway.saved, vec![next]);
    }

    #[test]
    fn remove_skill_inexistente_no_persiste() {
        let mut gateway = FakeSkillGateway::new();
        let current = vec![skill_source("openai", "OpenAI Skills", "openai/skills")];
        let next = remove_skill_catalog_source(&mut gateway, current.clone(), "no-existe")
            .expect("sin cambios");
        assert_eq!(next, current);
        assert!(gateway.saved.is_empty());
    }

    #[test]
    fn restore_default_skill_pide_las_de_por_defecto_y_las_guarda() {
        let mut gateway = FakeSkillGateway::new();
        let sources = restore_default_skill_catalog_sources(&mut gateway).expect("restauración");
        assert_eq!(sources.len(), 1);
        assert_eq!(gateway.restore_calls, 1);
    }

    #[test]
    fn scan_skill_delega_en_el_gateway() {
        let mut gateway = FakeSkillGateway::new();
        gateway.scan_result = vec![CatalogSkill {
            id: "a".into(),
            name: "A".into(),
            description: String::new(),
            subpath: "a".into(),
            source_id: "openai".into(),
            repo: "openai/skills".into(),
            installed: false,
        }];
        let source = skill_source("openai", "OpenAI Skills", "openai/skills");
        let items = scan_skill_catalog_source(&mut gateway, &source).expect("escaneo");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "a");
        assert_eq!(gateway.scan_calls, 1);
    }

    #[test]
    fn install_skills_normaliza_deduplica_y_aplica_la_politica() {
        let mut gateway = FakeSkillGateway::new();
        let source = skill_source("openai", "OpenAI Skills", "openai/skills");
        let subpaths = vec![
            " skills/a ".to_string(),
            "skills/a".to_string(),
            "skills/b".to_string(),
        ];
        install_catalog_skills(&mut gateway, &source, &subpaths, "overwrite").expect("instala");
        assert_eq!(gateway.install_calls.len(), 1);
        let (sent_source, clean, policy) = &gateway.install_calls[0];
        assert_eq!(sent_source, &source);
        assert_eq!(clean, &vec!["skills/a".to_string(), "skills/b".to_string()]);
        assert_eq!(policy, "overwrite");
    }

    #[test]
    fn install_skills_rechaza_traversal_y_carpeta_vacia() {
        let mut gateway = FakeSkillGateway::new();
        let source = skill_source("openai", "OpenAI Skills", "openai/skills");
        let traversal =
            install_catalog_skills(&mut gateway, &source, &["../fuera".to_string()], "skip")
                .unwrap_err();
        assert!(traversal.contains("«..»"));
        let empty =
            install_catalog_skills(&mut gateway, &source, &["".to_string()], "skip").unwrap_err();
        assert!(empty.contains("Falta"));
        assert!(gateway.install_calls.is_empty());
    }

    #[test]
    fn install_skills_sin_seleccion_no_llama_al_gateway() {
        let mut gateway = FakeSkillGateway::new();
        let source = skill_source("openai", "OpenAI Skills", "openai/skills");
        let result = install_catalog_skills(&mut gateway, &source, &[], "skip").expect("vacío");
        assert!(result.is_empty());
        assert!(gateway.install_calls.is_empty());
    }
}
