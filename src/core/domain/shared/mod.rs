//! Utilidades de dominio compartidas, portadas desde
//! `OpenConfApp/src/domain/shared`.

pub mod collections;
pub mod errors;
pub mod format;
pub mod paths;
pub mod url;

pub use collections::{toggle_map_value, toggle_set_value};
pub use errors::{error_text, error_text_json, error_text_or};
pub use format::{format_bytes, format_duration, format_percent, format_relative_time};
pub use paths::{folder_name, slugify};
pub use url::safe_external_url;
