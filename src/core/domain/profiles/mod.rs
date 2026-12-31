//! Lógica pura de perfiles, portada de `OpenConfApp/src/domain/profiles`.

pub mod code_mode;
pub mod provider_discovery;

pub use code_mode::{code_mode_enabled, is_execute_deny, with_code_mode};
pub use provider_discovery::{
    PROVIDER_DISCOVERY_FORMATS, PROVIDER_DISCOVERY_OPTIONS, ProviderDiscoveryOption,
    clean_provider_discovery, clean_provider_discovery_raw, is_provider_discovery_format,
    parse_provider_discovery_format, with_provider_discovery,
};
