//! Catálogo de modelos/agentes del workspace y resolución de la selección,
//! portado de `OpenConfApp/src/domain/chat/selection.ts`.

use crate::core::model::ModelDetail;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelRef {
    pub provider_id: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelOption {
    pub key: String,
    pub provider_id: String,
    pub id: String,
    pub name: String,
    pub variants: Vec<String>,
    pub details: Option<ModelDetail>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentOption {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogVariant {
    pub id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogLimit {
    pub context: Option<u64>,
}

/// Forma estructural del catálogo del servidor (sin tipos del cliente).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatalogModel {
    pub provider_id: String,
    pub id: String,
    pub model_id: Option<String>,
    pub name: String,
    pub enabled: Option<bool>,
    pub kind: Option<String>,
    pub variants: Vec<CatalogVariant>,
    pub limit: Option<CatalogLimit>,
    pub details: Option<ModelDetail>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogAgent {
    pub id: String,
    pub name: String,
    pub hidden: Option<bool>,
    pub mode: Option<String>,
}

pub fn model_key(provider_id: &str, id: &str) -> String {
    format!("{provider_id}/{id}")
}

/// Nombre visible de un modelo del catálogo; cae al id si ya no está.
pub fn model_label(models: &[ModelOption], model: Option<&ModelRef>) -> String {
    let Some(model) = model else {
        return String::new();
    };
    models
        .iter()
        .find(|item| item.provider_id == model.provider_id && item.id == model.id)
        .map(|item| item.name.clone())
        .unwrap_or_else(|| model.id.clone())
}

/// Nombre visible de un agente del catálogo; cae al id si ya no está.
pub fn agent_label(agents: &[AgentOption], id: Option<&str>) -> String {
    let Some(id) = id.filter(|id| !id.is_empty()) else {
        return String::new();
    };
    agents
        .iter()
        .find(|agent| agent.id == id)
        .map(|agent| agent.name.clone())
        .unwrap_or_else(|| id.to_string())
}

/// Agrupa el catálogo por proveedor conservando el orden de llegada.
pub fn group_models_by_provider(models: &[ModelOption]) -> Vec<(String, Vec<ModelOption>)> {
    let mut groups: Vec<(String, Vec<ModelOption>)> = Vec::new();
    for model in models {
        if let Some((_, list)) = groups.iter_mut().find(|(id, _)| id == &model.provider_id) {
            list.push(model.clone());
        } else {
            groups.push((model.provider_id.clone(), vec![model.clone()]));
        }
    }
    groups
}

/// `providerID/modelID` → referencia. Devuelve `None` si falta el separador o
/// alguna de las dos partes; es la misma regla para perfil, feature y sesión.
pub fn parse_model_ref(raw: Option<&str>) -> Option<ModelRef> {
    let value = raw?.trim();
    if value.is_empty() {
        return None;
    }
    let slash = value.find('/')?;
    if slash == 0 || slash == value.len() - 1 {
        return None;
    }
    Some(ModelRef {
        provider_id: value[..slash].to_string(),
        id: value[slash + 1..].to_string(),
    })
}

fn compare_by_name(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}

pub fn to_model_options(list: &[CatalogModel]) -> Vec<ModelOption> {
    let mut options: Vec<ModelOption> = list
        .iter()
        .filter(|model| model.enabled != Some(false))
        .filter(|model| model.kind.as_deref().is_none_or(|kind| kind == "chat"))
        .map(|model| ModelOption {
            key: model_key(&model.provider_id, &model.id),
            provider_id: model.provider_id.clone(),
            id: model.id.clone(),
            name: model.name.clone(),
            variants: model.variants.iter().map(|variant| variant.id.clone()).collect(),
            details: model.details.clone(),
        })
        .collect();
    options.sort_by(|a, b| compare_by_name(&a.name, &b.name));
    options
}

/// Limita el catálogo a los modelos permitidos por el workspace. Si el servidor
/// no ofrece ninguno de los permitidos, devuelve el catálogo completo para no
/// bloquear el selector.
pub fn select_workspace_models(options: &[ModelOption], allowed: Option<&[String]>) -> Vec<ModelOption> {
    let keys: Vec<&str> = allowed
        .map(|allowed| allowed.iter().map(String::as_str).collect())
        .unwrap_or_default();
    if keys.is_empty() {
        return options.to_vec();
    }
    let filtered: Vec<ModelOption> = options
        .iter()
        .filter(|model| keys.contains(&model.key.as_str()))
        .cloned()
        .collect();
    if filtered.is_empty() {
        options.to_vec()
    } else {
        filtered
    }
}

pub fn to_agent_options(list: &[CatalogAgent]) -> Vec<AgentOption> {
    let mut options: Vec<AgentOption> = list
        .iter()
        .filter(|agent| agent.hidden != Some(true))
        .filter(|agent| agent.mode.as_deref() != Some("subagent"))
        .map(|agent| AgentOption {
            id: agent.id.clone(),
            name: agent.name.clone(),
        })
        .collect();
    options.sort_by(|a, b| compare_by_name(&a.name, &b.name));
    options
}

pub struct ModelChoiceInput<'a> {
    pub current: &'a str,
    pub saved: Option<&'a str>,
    pub workspace_model: Option<&'a str>,
    pub server_default: Option<&'a ModelRef>,
    pub options: &'a [ModelOption],
}

pub fn resolve_model_choice(input: &ModelChoiceInput<'_>) -> String {
    let available = |key: &str| input.options.iter().any(|model| model.key == key);
    if !input.current.is_empty() && available(input.current) {
        return input.current.to_string();
    }
    if let Some(saved) = input.saved
        && !saved.is_empty()
        && available(saved)
    {
        return saved.to_string();
    }
    if let Some(workspace) = input.workspace_model {
        let from_workspace = workspace.trim();
        if !from_workspace.is_empty() && available(from_workspace) {
            return from_workspace.to_string();
        }
    }
    if let Some(server_default) = input.server_default {
        let fallback = model_key(&server_default.provider_id, &server_default.id);
        if available(&fallback) {
            return fallback;
        }
    }
    input
        .options
        .first()
        .map(|model| model.key.clone())
        .unwrap_or_default()
}

pub struct AgentChoiceInput<'a> {
    pub current: &'a str,
    pub saved: Option<&'a str>,
    pub options: &'a [AgentOption],
}

pub fn resolve_agent_choice(input: &AgentChoiceInput<'_>) -> String {
    let available = |id: &str| input.options.iter().any(|agent| agent.id == id);
    if !input.current.is_empty() && available(input.current) {
        return input.current.to_string();
    }
    if let Some(saved) = input.saved
        && !saved.is_empty()
        && available(saved)
    {
        return saved.to_string();
    }
    if available("build") {
        return "build".to_string();
    }
    input
        .options
        .first()
        .map(|agent| agent.id.clone())
        .unwrap_or_default()
}

/// La variante solo vale si el modelo seleccionado la soporta.
pub fn effective_variant(variant: &str, model: Option<&ModelOption>) -> String {
    if variant.is_empty() {
        return String::new();
    }
    match model {
        Some(model) if model.variants.iter().any(|item| item == variant) => variant.to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variant(id: &str) -> CatalogVariant {
        CatalogVariant { id: id.into() }
    }

    fn catalog_model(
        provider: &str,
        id: &str,
        name: &str,
        variants: Vec<CatalogVariant>,
        enabled: Option<bool>,
        kind: Option<&str>,
    ) -> CatalogModel {
        CatalogModel {
            provider_id: provider.into(),
            id: id.into(),
            name: name.into(),
            variants,
            enabled,
            kind: kind.map(str::to_string),
            ..Default::default()
        }
    }

    fn catalog() -> Vec<CatalogModel> {
        vec![
            catalog_model("anthropic", "claude", "Claude", vec![variant("high")], None, None),
            catalog_model("openai", "gpt", "GPT", vec![], None, None),
            catalog_model("x", "disabled", "Disabled", vec![], Some(false), None),
            catalog_model("x", "embed", "Embed", vec![], None, Some("embedding")),
            catalog_model("x", "chat-explicit", "Chat Explicit", vec![], None, Some("chat")),
        ]
    }

    fn allowed(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn model_key_provider_id() {
        assert_eq!(model_key("anthropic", "claude"), "anthropic/claude");
    }

    #[test]
    fn to_model_options_filtra_y_ordena() {
        let options = to_model_options(&catalog());
        assert_eq!(
            options.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
            vec!["Chat Explicit", "Claude", "GPT"]
        );
        assert_eq!(
            options[1],
            ModelOption {
                key: "anthropic/claude".into(),
                provider_id: "anthropic".into(),
                id: "claude".into(),
                name: "Claude".into(),
                variants: vec!["high".into()],
                details: None,
            }
        );
    }

    #[test]
    fn to_model_options_acepta_type_ausente_como_chat() {
        assert!(to_model_options(&catalog()).iter().any(|o| o.id == "gpt"));
    }

    #[test]
    fn select_workspace_models_respeta_lista_con_fallback() {
        let options = to_model_options(&catalog());
        assert_eq!(select_workspace_models(&options, None), options);
        assert_eq!(select_workspace_models(&options, Some(&[])), options);
        assert_eq!(
            select_workspace_models(&options, Some(&allowed(&["openai/gpt"])))
                .iter()
                .map(|m| m.key.as_str())
                .collect::<Vec<_>>(),
            vec!["openai/gpt"]
        );
        assert_eq!(
            select_workspace_models(
                &options,
                Some(&allowed(&["opencode-go/deepseek-v4.1-flash"]))
            ),
            options
        );
    }

    #[test]
    fn to_agent_options_filtra_hidden_y_subagent() {
        let agents = vec![
            CatalogAgent { id: "build".into(), name: "Build".into(), ..Default::default() },
            CatalogAgent { id: "plan".into(), name: "Plan".into(), ..Default::default() },
            CatalogAgent {
                id: "hidden".into(),
                name: "Hidden".into(),
                hidden: Some(true),
                ..Default::default()
            },
            CatalogAgent {
                id: "sub".into(),
                name: "Sub".into(),
                mode: Some("subagent".into()),
                ..Default::default()
            },
        ];
        assert_eq!(
            to_agent_options(&agents),
            vec![
                AgentOption { id: "build".into(), name: "Build".into() },
                AgentOption { id: "plan".into(), name: "Plan".into() },
            ]
        );
    }

    #[test]
    fn resolve_model_choice_prioridades() {
        let options = to_model_options(&catalog());
        let base = ModelChoiceInput {
            current: "",
            saved: None,
            workspace_model: None,
            server_default: None,
            options: &options,
        };
        let resolve = |current: &str,
                       saved: Option<&str>,
                       workspace_model: Option<&str>,
                       server_default: Option<ModelRef>| {
            resolve_model_choice(&ModelChoiceInput {
                current,
                saved,
                workspace_model,
                server_default: server_default.as_ref(),
                options: &options,
            })
        };
        assert_eq!(resolve("openai/gpt", Some("anthropic/claude"), None, None), "openai/gpt");
        assert_eq!(resolve("x/no", Some("anthropic/claude"), None, None), "anthropic/claude");
        assert_eq!(resolve("", Some("x/no"), Some("  openai/gpt  "), None), "openai/gpt");
        assert_eq!(
            resolve("", None, Some("   "), Some(ModelRef { provider_id: "anthropic".into(), id: "claude".into() })),
            "anthropic/claude"
        );
        assert_eq!(
            resolve("", None, Some("x/no"), Some(ModelRef { provider_id: "openai".into(), id: "gpt".into() })),
            "openai/gpt"
        );
        assert_eq!(
            resolve("", None, None, Some(ModelRef { provider_id: "x".into(), id: "no".into() })),
            options[0].key
        );
        assert_eq!(resolve_model_choice(&base), options[0].key);
        let empty: Vec<ModelOption> = vec![];
        assert_eq!(
            resolve_model_choice(&ModelChoiceInput {
                options: &empty,
                ..base
            }),
            ""
        );
    }

    #[test]
    fn resolve_agent_choice_prioridades() {
        let options = vec![
            AgentOption { id: "plan".into(), name: "Plan".into() },
            AgentOption { id: "build".into(), name: "Build".into() },
        ];
        let resolve = |current: &str, saved: Option<&str>, options: &[AgentOption]| {
            resolve_agent_choice(&AgentChoiceInput {
                current,
                saved,
                options,
            })
        };
        assert_eq!(resolve("plan", Some("build"), &options), "plan");
        assert_eq!(resolve("x", Some("plan"), &options), "plan");
        assert_eq!(resolve("", None, &options), "build");
        let only_plan = vec![AgentOption { id: "plan".into(), name: "Plan".into() }];
        assert_eq!(resolve("", None, &only_plan), "plan");
        assert_eq!(resolve("", None, &[]), "");
    }

    fn model_option(variants: Vec<&str>) -> ModelOption {
        ModelOption {
            key: "anthropic/claude".into(),
            provider_id: "anthropic".into(),
            id: "claude".into(),
            name: "Claude".into(),
            variants: variants.into_iter().map(str::to_string).collect(),
            details: None,
        }
    }

    #[test]
    fn effective_variant_respeta_soporte() {
        let model = model_option(vec!["high", "max"]);
        assert_eq!(effective_variant("high", Some(&model)), "high");
        assert_eq!(effective_variant("low", Some(&model)), "");
        assert_eq!(effective_variant("high", Some(&model_option(vec![]))), "");
        assert_eq!(effective_variant("high", None), "");
        assert_eq!(effective_variant("", Some(&model)), "");
    }

    #[test]
    fn parse_model_ref_semantica() {
        assert_eq!(
            parse_model_ref(Some("anthropic/claude")),
            Some(ModelRef { provider_id: "anthropic".into(), id: "claude".into() })
        );
        assert_eq!(
            parse_model_ref(Some(" openai/gpt/extra ")),
            Some(ModelRef { provider_id: "openai".into(), id: "gpt/extra".into() })
        );
        assert_eq!(parse_model_ref(Some("claude")), None);
        assert_eq!(parse_model_ref(Some("/claude")), None);
        assert_eq!(parse_model_ref(Some("anthropic/")), None);
        assert_eq!(parse_model_ref(Some("")), None);
        assert_eq!(parse_model_ref(None), None);
    }

    #[test]
    fn model_label_y_agent_label_caen_al_id() {
        let models = to_model_options(&catalog());
        let claude = ModelRef { provider_id: "anthropic".into(), id: "claude".into() };
        assert_eq!(model_label(&models, Some(&claude)), "Claude");
        let gone = ModelRef { provider_id: "x".into(), id: "gone".into() };
        assert_eq!(model_label(&models, Some(&gone)), "gone");
        assert_eq!(model_label(&models, None), "");

        let agents = vec![AgentOption { id: "build".into(), name: "Build".into() }];
        assert_eq!(agent_label(&agents, Some("build")), "Build");
        assert_eq!(agent_label(&agents, Some("gone")), "gone");
        assert_eq!(agent_label(&agents, None), "");
        assert_eq!(agent_label(&agents, Some("")), "");
    }

    #[test]
    fn group_models_by_provider_conserva_orden() {
        let models = to_model_options(&catalog());
        let groups = group_models_by_provider(&models);
        let providers: Vec<&str> = groups.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(providers, vec!["x", "anthropic", "openai"]);
        let (_, x_models) = &groups[0];
        assert_eq!(x_models.len(), 1);
        assert_eq!(x_models[0].id, "chat-explicit");
        assert!(group_models_by_provider(&[]).is_empty());
    }
}
