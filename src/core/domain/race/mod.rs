//! Carrera multi-run (el mismo encargo a varios modelos en paralelo), portada
//! de `OpenConfApp/src/domain/race`.
//!
//! - `state`: creación, máquina de estados, eventos, totales y limpieza.
//! - `estimate`: estimación de tokens y coste.
//! - `labels`: etiquetas y textos de confirmación.
//! - `serialize`: serializar, parsear, normalizar y recuperar.

pub mod estimate;
pub mod labels;
pub mod serialize;
pub mod state;

#[cfg(test)]
mod test_support;

pub use estimate::*;
pub use labels::*;
pub use serialize::*;
pub use state::*;
