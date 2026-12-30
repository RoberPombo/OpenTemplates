//! Casos de uso de la app, adaptados de los antiguos comandos Tauri.
//! Sin `tauri`: reciben `&AppState` y pueden llamarse directamente desde Slint.

pub mod common;
pub mod features;
pub mod git_gh;
pub mod library;
pub mod lifecycle;
pub mod preview;
pub mod profiles;
pub mod repos;
pub mod session_files;
pub mod settings;
#[cfg(test)]
mod tests;
pub mod workspaces;
