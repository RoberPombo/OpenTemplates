//! Contextos de opencode: lógica pura de presentación y limpieza manual,
//! portada de `OpenConfApp/src/domain/contexts`.

pub mod cleanup;
pub mod gc;

pub use cleanup::{
    ContextsGateway, cleanup_confirmation_message, cleanup_contexts,
};
pub use gc::{format_bytes, total_bytes};
