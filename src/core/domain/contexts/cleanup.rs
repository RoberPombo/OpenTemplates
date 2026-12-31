//! Borrado manual de contextos de opencode sin uso, portado de
//! `OpenConfApp/src/domain/usecases/CleanupContexts.ts`.
//!
//! Política: nunca borra por iniciativa propia; pide confirmación explícita con
//! recuento y espacio liberado. El gateway real es
//! `commands::lifecycle::delete_contexts`, que revalida referencias y
//! servidores antes de borrar.

use crate::core::context_gc::{ContextCandidate, ContextGcOutcome};
use crate::core::domain::contexts::gc::{format_bytes, total_bytes};
use crate::core::domain::features::usecases::{ConfirmDialog, ConfirmOptions};

/// Métodos del gateway de contextos que usa el caso de uso.
pub trait ContextsGateway {
    fn delete(&mut self, hashes: Vec<String>) -> Result<ContextGcOutcome, String>;
}

fn cleanup_options() -> ConfirmOptions {
    ConfirmOptions {
        title: Some("Borrar contextos".into()),
        confirm_label: Some("Borrar".into()),
        tone: Some("danger".into()),
        ..ConfirmOptions::default()
    }
}

/// Mensaje de confirmación con recuento y espacio a liberar.
pub fn cleanup_confirmation_message(candidates: &[ContextCandidate]) -> String {
    let count = candidates.len();
    let what = if count == 1 {
        "1 contexto".to_string()
    } else {
        format!("{count} contextos")
    };
    format!(
        "¿Borrar {what} de opencode?\n\
         Se liberarán {} y se perderán sus sesiones y su configuración materializada.\n\
         No se puede deshacer. No se tocará ningún contexto asociado a un workspace ni ninguno con servidor activo.",
        format_bytes(total_bytes(candidates) as f64)
    )
}

/// Pide confirmación y, solo si se acepta, borra las huellas elegidas.
pub fn cleanup_contexts<G: ContextsGateway, C: ConfirmDialog>(
    gateway: &mut G,
    confirm: &mut C,
    candidates: &[ContextCandidate],
) -> Result<Option<ContextGcOutcome>, String> {
    if candidates.is_empty() {
        return Ok(None);
    }
    let message = cleanup_confirmation_message(candidates);
    if !confirm.confirm(&message, &cleanup_options())? {
        return Ok(None);
    }
    let hashes = candidates
        .iter()
        .map(|candidate| candidate.hash.clone())
        .collect();
    gateway.delete(hashes).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::context_gc::{ContextGcError, ContextGcSkip};

    fn candidate(hash: &str, size_bytes: u64) -> ContextCandidate {
        ContextCandidate {
            hash: hash.into(),
            root: Some("/repo".into()),
            size_bytes,
            updated_at: 0,
            stale_workspaces: Vec::new(),
        }
    }

    fn outcome() -> ContextGcOutcome {
        ContextGcOutcome {
            deleted: vec!["h1".into()],
            skipped: Vec::new(),
            errors: Vec::new(),
            freed_bytes: 2048,
        }
    }

    struct FakeGateway {
        outcome: ContextGcOutcome,
        deleted: Vec<Vec<String>>,
    }

    impl ContextsGateway for FakeGateway {
        fn delete(&mut self, hashes: Vec<String>) -> Result<ContextGcOutcome, String> {
            self.deleted.push(hashes);
            Ok(self.outcome.clone())
        }
    }

    struct FakeConfirm {
        answer: bool,
        calls: Vec<(String, ConfirmOptions)>,
    }

    impl ConfirmDialog for FakeConfirm {
        fn confirm(&mut self, message: &str, options: &ConfirmOptions) -> Result<bool, String> {
            self.calls.push((message.to_string(), options.clone()));
            Ok(self.answer)
        }
    }

    fn setup(confirmed: bool) -> (FakeGateway, FakeConfirm) {
        (
            FakeGateway {
                outcome: outcome(),
                deleted: Vec::new(),
            },
            FakeConfirm {
                answer: confirmed,
                calls: Vec::new(),
            },
        )
    }

    #[test]
    fn confirmar_envia_solo_las_huellas_elegidas() {
        let (mut gateway, mut confirm) = setup(true);
        let expected = outcome();
        let result = cleanup_contexts(
            &mut gateway,
            &mut confirm,
            &[candidate("h1", 2048), candidate("h2", 1024)],
        )
        .unwrap();

        assert_eq!(result, Some(expected));
        assert_eq!(confirm.calls.len(), 1);
        let (message, options) = &confirm.calls[0];
        assert!(message.contains("2 contextos"), "{message}");
        assert!(message.contains("3.0 kB"), "{message}");
        assert_eq!(options.title.as_deref(), Some("Borrar contextos"));
        assert_eq!(options.confirm_label.as_deref(), Some("Borrar"));
        assert_eq!(options.tone.as_deref(), Some("danger"));
        assert_eq!(gateway.deleted, vec![vec!["h1".to_string(), "h2".to_string()]]);
    }

    #[test]
    fn cancelar_la_confirmacion_no_llama_al_gateway() {
        let (mut gateway, mut confirm) = setup(false);
        let result =
            cleanup_contexts(&mut gateway, &mut confirm, &[candidate("h1", 2048)]).unwrap();

        assert_eq!(result, None);
        assert!(gateway.deleted.is_empty());
    }

    #[test]
    fn sin_seleccion_no_pide_confirmacion_ni_borra() {
        let (mut gateway, mut confirm) = setup(true);
        let result = cleanup_contexts(&mut gateway, &mut confirm, &[]).unwrap();

        assert_eq!(result, None);
        assert!(confirm.calls.is_empty());
        assert!(gateway.deleted.is_empty());
    }

    #[test]
    fn mensaje_singular_y_error_del_gateway() {
        let single = cleanup_confirmation_message(&[candidate("h1", 2048)]);
        assert!(single.contains("1 contexto"), "{single}");
        assert!(single.contains("2.0 kB"), "{single}");

        struct FailingGateway;
        impl ContextsGateway for FailingGateway {
            fn delete(&mut self, _hashes: Vec<String>) -> Result<ContextGcOutcome, String> {
                Err("fallo al borrar".into())
            }
        }
        let mut gateway = FailingGateway;
        let mut confirm = FakeConfirm {
            answer: true,
            calls: Vec::new(),
        };
        let error =
            cleanup_contexts(&mut gateway, &mut confirm, &[candidate("h1", 1)]).unwrap_err();
        assert_eq!(error, "fallo al borrar");
    }

    #[test]
    fn resume_el_resultado_con_skips_y_errores_sin_perder_campos() {
        // Comprueba que el tipo reutilizado de `context_gc` conserva todos los
        // datos del resultado al atravesar el caso de uso.
        let skipped = ContextGcSkip {
            hash: "h-skip".into(),
            reason: "servidor activo".into(),
        };
        let failure = ContextGcError {
            hash: "h-error".into(),
            message: "permiso denegado".into(),
        };
        let mut gateway = FakeGateway {
            outcome: ContextGcOutcome {
                deleted: vec!["h1".into()],
                skipped: vec![skipped.clone()],
                errors: vec![failure.clone()],
                freed_bytes: 4096,
            },
            deleted: Vec::new(),
        };
        let mut confirm = FakeConfirm {
            answer: true,
            calls: Vec::new(),
        };
        let result =
            cleanup_contexts(&mut gateway, &mut confirm, &[candidate("h1", 2048)])
                .unwrap()
                .unwrap();
        assert_eq!(result.skipped, vec![skipped]);
        assert_eq!(result.errors, vec![failure]);
        assert_eq!(result.freed_bytes, 4096);
    }
}
