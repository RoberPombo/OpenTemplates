//! Resultado de materializar una feature en worktrees (adaptador Rust),
//! portado de `OpenConfApp/src/domain/features/provision.ts`.
//!
//! El módulo TS solo declara los tipos; en Rust ya viven en `core::model` y se
//! reexportan aquí para que el dominio de features los exponga.

pub use crate::core::model::{FeatureProvisionOutcome, ProvisionedWorktree};
