//! Núcleo Rust copiado poco a poco desde `OpenConfApp/src-tauri/src`.
//! Los módulos originales no se modifican: se copian aquí y se adaptan
//! (quitar `tauri`, exponer API pública) a medida que la UI Slint los necesita.

pub mod catalog_http;
pub mod catalog_store;
pub mod config;
pub mod issue;
pub mod library;
pub mod model;
pub mod process;
pub mod profiles;
pub mod resources;
pub mod store;
