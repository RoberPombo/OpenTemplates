//! Núcleo Rust copiado poco a poco desde `OpenConfApp/src-tauri/src`.
//! Los módulos originales no se modifican: se copian aquí y se adaptan
//! (quitar `tauri`, exponer API pública) a medida que la UI Slint los necesita.

pub mod artifacts;
pub mod commands;
pub mod bootstrap;
pub mod bootstrap_candidates;
pub mod boot;
pub mod catalog_http;
pub mod catalog_store;
pub mod chat_client;
pub mod config;
pub mod context;
pub mod context_gc;
pub mod context_lifecycle;
pub mod domain;
pub mod feature_delete;
pub mod feature_runner;
pub mod features;
pub mod gh;
pub mod git;
pub mod issue;
pub mod library;
pub mod mcp_catalog;
pub mod model;
pub mod plugin_catalog;
pub mod preview;
pub mod preview_proxy;
pub mod process;
pub mod profiles;
pub mod resources;
pub mod runner;
pub mod server;
pub mod skill_catalog;
pub mod state;
pub mod store;
pub mod terminal;
pub mod updater;
