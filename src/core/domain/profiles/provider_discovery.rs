//! Descubrimiento de modelos de proveedores propios, portado de
//! `profiles/providerDiscovery.ts`.
//!
//! El perfil guarda solo el formato por proveedor; Rust lo inyecta sobre el
//! proveedor que ya venga en la config global.

use std::collections::BTreeMap;

use crate::core::model::ProviderDiscoveryFormat;

pub const PROVIDER_DISCOVERY_FORMATS: [ProviderDiscoveryFormat; 3] = [
    ProviderDiscoveryFormat::Openai,
    ProviderDiscoveryFormat::Openrouter,
    ProviderDiscoveryFormat::Litellm,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderDiscoveryOption {
    pub value: &'static str,
    pub label: &'static str,
}

pub const PROVIDER_DISCOVERY_OPTIONS: [ProviderDiscoveryOption; 4] = [
    ProviderDiscoveryOption {
        value: "",
        label: "Sin descubrimiento",
    },
    ProviderDiscoveryOption {
        value: "openai",
        label: "OpenAI",
    },
    ProviderDiscoveryOption {
        value: "openrouter",
        label: "OpenRouter",
    },
    ProviderDiscoveryOption {
        value: "litellm",
        label: "LiteLLM",
    },
];

/// Convierte el texto que entiende opencode 2.6 en el formato tipado.
pub fn parse_provider_discovery_format(value: &str) -> Option<ProviderDiscoveryFormat> {
    match value {
        "openai" => Some(ProviderDiscoveryFormat::Openai),
        "openrouter" => Some(ProviderDiscoveryFormat::Openrouter),
        "litellm" => Some(ProviderDiscoveryFormat::Litellm),
        _ => None,
    }
}

pub fn is_provider_discovery_format(value: &str) -> bool {
    parse_provider_discovery_format(value).is_some()
}

/// Añade, cambia o quita el formato de un proveedor sin mutar el mapa original.
pub fn with_provider_discovery(
    current: Option<&BTreeMap<String, ProviderDiscoveryFormat>>,
    provider_id: &str,
    format: Option<ProviderDiscoveryFormat>,
) -> BTreeMap<String, ProviderDiscoveryFormat> {
    let mut next = current.cloned().unwrap_or_default();
    let id = provider_id.trim();
    if id.is_empty() {
        return next;
    }
    match format {
        Some(format) => {
            next.insert(id.to_string(), format);
        }
        None => {
            next.remove(id);
        }
    }
    next
}

/// Normaliza el mapa antes de guardar: ids recortados, sin vacíos ni duplicados.
pub fn clean_provider_discovery(
    entries: &BTreeMap<String, ProviderDiscoveryFormat>,
) -> BTreeMap<String, ProviderDiscoveryFormat> {
    let mut next = BTreeMap::new();
    for (raw_id, format) in entries {
        let id = raw_id.trim();
        if !id.is_empty() {
            next.insert(id.to_string(), *format);
        }
    }
    next
}

/// Igual que `clean_provider_discovery` pero partiendo de strings sin validar:
/// descarta formatos desconocidos.
pub fn clean_provider_discovery_raw(
    entries: &BTreeMap<String, String>,
) -> BTreeMap<String, ProviderDiscoveryFormat> {
    let mut next = BTreeMap::new();
    for (raw_id, format) in entries {
        let id = raw_id.trim();
        if id.is_empty() {
            continue;
        }
        if let Some(format) = parse_provider_discovery_format(format) {
            next.insert(id.to_string(), format);
        }
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valida_los_formatos_que_entiende_opencode() {
        assert!(is_provider_discovery_format("openai"));
        assert!(is_provider_discovery_format("openrouter"));
        assert!(is_provider_discovery_format("litellm"));
        assert!(!is_provider_discovery_format("anthropic"));
        assert!(!is_provider_discovery_format(""));
    }

    #[test]
    fn opciones_incluyen_sin_descubrimiento_y_los_tres_formatos() {
        let values: Vec<&str> = PROVIDER_DISCOVERY_OPTIONS
            .iter()
            .map(|option| option.value)
            .collect();
        assert_eq!(values, ["", "openai", "openrouter", "litellm"]);
        assert_eq!(PROVIDER_DISCOVERY_FORMATS.len(), 3);
    }

    #[test]
    fn anadir_cambiar_y_quitar_conserva_el_resto_de_proveedores() {
        let base = BTreeMap::from([("ollama".to_string(), ProviderDiscoveryFormat::Openai)]);
        let added =
            with_provider_discovery(Some(&base), "vllm", Some(ProviderDiscoveryFormat::Litellm));
        assert_eq!(
            added,
            BTreeMap::from([
                ("ollama".to_string(), ProviderDiscoveryFormat::Openai),
                ("vllm".to_string(), ProviderDiscoveryFormat::Litellm),
            ])
        );
        assert_eq!(
            with_provider_discovery(Some(&base), "ollama", None),
            BTreeMap::new()
        );
        assert_eq!(
            base,
            BTreeMap::from([("ollama".to_string(), ProviderDiscoveryFormat::Openai)])
        );
    }

    #[test]
    fn ignora_proveedores_vacios_y_recorta_espacios() {
        let base = BTreeMap::from([("ollama".to_string(), ProviderDiscoveryFormat::Openai)]);
        assert_eq!(
            with_provider_discovery(Some(&base), "  ", Some(ProviderDiscoveryFormat::Litellm)),
            base
        );
        let next = with_provider_discovery(
            Some(&BTreeMap::new()),
            " vllm ",
            Some(ProviderDiscoveryFormat::Openrouter),
        );
        assert_eq!(next.get("vllm"), Some(&ProviderDiscoveryFormat::Openrouter));
    }

    #[test]
    fn limpia_ids_vacios_y_recorta_espacios() {
        let current = BTreeMap::from([
            (" ollama ".to_string(), ProviderDiscoveryFormat::Openai),
            ("  ".to_string(), ProviderDiscoveryFormat::Litellm),
        ]);
        assert_eq!(
            clean_provider_discovery(&current),
            BTreeMap::from([("ollama".to_string(), ProviderDiscoveryFormat::Openai)])
        );
    }

    #[test]
    fn limpia_formatos_desconocidos_en_el_mapa_crudo() {
        let raw = BTreeMap::from([
            (" ollama ".to_string(), "openai".to_string()),
            ("  ".to_string(), "litellm".to_string()),
            ("vllm".to_string(), "desconocido".to_string()),
        ]);
        assert_eq!(
            clean_provider_discovery_raw(&raw),
            BTreeMap::from([("ollama".to_string(), ProviderDiscoveryFormat::Openai)])
        );
    }
}
