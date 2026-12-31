//! Mapeo de las confirmaciones de la app a un único modal con backdrop.
//!
//! Los textos y etiquetas salen de las confirmaciones que usa el frontend
//! original; la UI solo pinta el `OverlaySpec` y devuelve confirmar/cancelar.

use crate::AppWindow;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayContext {
    pub name: String,
    pub path: String,
    pub warning: String,
    pub count: usize,
    pub custom_title: String,
    pub custom_message: String,
    pub danger: bool,
    pub worktree: bool,
    pub branch: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlaySpec {
    pub action: String,
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub cancel_label: String,
    pub danger: bool,
    /// El modal de borrado de feature pinta además entradas y opción de forzar.
    pub shows_feature_detail: bool,
}

pub const DELETE_CONTEXTS: &str = "delete-contexts";
pub const OVERWRITE_SESSION_FILE: &str = "overwrite-session-file";
pub const COMMIT_CHANGES: &str = "commit-changes";
pub const DELETE_FEATURE: &str = "delete-feature";
pub const RACE_ACTION: &str = "race-action";
pub const REMOVE_REPO: &str = "remove-repo";
pub const DELETE_PROFILE: &str = "delete-profile";
pub const DELETE_SUBPROFILE: &str = "delete-subprofile";
pub const DELETE_WORKSPACE: &str = "delete-workspace";
pub const DELETE_WORKSPACE_FORCE: &str = "delete-workspace-force";

fn quoted(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        "este elemento".to_string()
    } else {
        format!("«{value}»")
    }
}

/// Construye el modal para una acción conocida. Devuelve `None` si la acción
/// no tiene confirmación (no se abre ningún overlay).
/// Vuelca un `OverlaySpec` en las propiedades del modal de Slint.
pub fn apply_overlay_spec(app: &AppWindow, spec: &OverlaySpec) {
    app.set_overlay_action(spec.action.as_str().into());
    app.set_overlay_title(spec.title.as_str().into());
    app.set_overlay_message(spec.message.as_str().into());
    app.set_overlay_confirm_label(spec.confirm_label.as_str().into());
    app.set_overlay_cancel_label(spec.cancel_label.as_str().into());
    app.set_overlay_danger(spec.danger);
    app.set_overlay_shows_feature_detail(spec.shows_feature_detail);
    app.set_overlay_visible(true);
}

pub fn overlay_for(action: &str, context: &OverlayContext) -> Option<OverlaySpec> {
    match action {
        DELETE_CONTEXTS => Some(OverlaySpec {
            action: action.into(),
            title: "Borrar contextos".into(),
            message: format!(
                "¿Borrar {} contexto(s) candidato(s)? Se perderán sus sesiones y su configuración materializada. No se puede deshacer y no se tocará ningún contexto asociado ni con servidor activo.",
                context.count
            ),
            confirm_label: "Confirmar borrado".into(),
            cancel_label: "Cancelar".into(),
            danger: true,
            shows_feature_detail: false,
        }),
        OVERWRITE_SESSION_FILE => {
            let message = if context.path.trim().is_empty() {
                "El archivo ya existe. ¿Quieres sobrescribirlo?".to_string()
            } else {
                format!(
                    "Ya existe un archivo en {}. ¿Sobrescribirlo? Se pedirá un ticket nuevo y se reemplazará su contenido.",
                    context.path.trim()
                )
            };
            Some(OverlaySpec {
                action: action.into(),
                title: "Sobrescribir archivo".into(),
                message,
                confirm_label: "Sobrescribir".into(),
                cancel_label: "Cancelar".into(),
                danger: true,
                shows_feature_detail: false,
            })
        }
        COMMIT_CHANGES => {
            let warning = context.warning.trim();
            let message = if warning.is_empty() {
                "Hay cambios sin preparar. ¿Commitear solo lo preparado?".to_string()
            } else {
                format!("{warning}\n\n¿Commitear solo lo preparado?")
            };
            Some(OverlaySpec {
                action: action.into(),
                title: "Commit incompleto".into(),
                message,
                confirm_label: "Commitear".into(),
                cancel_label: "Cancelar".into(),
                danger: false,
                shows_feature_detail: false,
            })
        }
        DELETE_FEATURE => Some(OverlaySpec {
            action: action.into(),
            title: format!("Eliminar {}", quoted(&context.name)),
            message: "Se quitarán sus worktrees y se borrarán las ramas locales que creó. Las ramas base, publicadas en origin o en uso por otro worktree se conservan."
                .into(),
            confirm_label: "Eliminar feature".into(),
            cancel_label: "Cancelar".into(),
            danger: true,
            shows_feature_detail: true,
        }),
        RACE_ACTION => {
            let title = context.custom_title.trim();
            let message = context.custom_message.trim();
            Some(OverlaySpec {
                action: action.into(),
                title: if title.is_empty() {
                    "Confirmar acción de carrera".into()
                } else {
                    title.to_string()
                },
                message: if message.is_empty() {
                    "¿Aplicar esta acción sobre la carrera?".into()
                } else {
                    message.to_string()
                },
                confirm_label: "Confirmar".into(),
                cancel_label: "Cancelar".into(),
                danger: context.danger,
                shows_feature_detail: false,
            })
        }
        REMOVE_REPO => Some(OverlaySpec {
            action: action.into(),
            title: "Quitar repositorio".into(),
            message: format!(
                "¿Quitar el repositorio {} de la app?",
                quoted(&context.name)
            ),
            confirm_label: "Quitar".into(),
            cancel_label: "Cancelar".into(),
            danger: true,
            shows_feature_detail: false,
        }),
        DELETE_PROFILE => Some(OverlaySpec {
            action: action.into(),
            title: "Borrar perfil".into(),
            message: format!(
                "¿Borrar el perfil {}? Los workspaces existentes conservan su selección congelada.",
                quoted(&context.name)
            ),
            confirm_label: "Borrar".into(),
            cancel_label: "Cancelar".into(),
            danger: true,
            shows_feature_detail: false,
        }),
        DELETE_SUBPROFILE => Some(OverlaySpec {
            action: action.into(),
            title: "Borrar subperfil".into(),
            message: format!(
                "¿Borrar el subperfil {}? Los targets que lo usen se quedarán sin esa capa.",
                quoted(&context.name)
            ),
            confirm_label: "Borrar".into(),
            cancel_label: "Cancelar".into(),
            danger: true,
            shows_feature_detail: false,
        }),
        DELETE_WORKSPACE => {
            let message = if context.worktree {
                let branch = context.branch.trim();
                let branch = if branch.is_empty() {
                    "de trabajo"
                } else {
                    branch
                };
                format!(
                    "¿Eliminar el workspace {}? Se parará el servidor y se quitará el worktree. La rama «{branch}» se conserva.",
                    quoted(&context.name)
                )
            } else {
                format!(
                    "¿Eliminar el workspace {}? Se parará el servidor y se quitará de la lista. La carpeta del proyecto no se toca.",
                    quoted(&context.name)
                )
            };
            Some(OverlaySpec {
                action: action.into(),
                title: "Eliminar workspace".into(),
                message,
                confirm_label: "Eliminar".into(),
                cancel_label: "Cancelar".into(),
                danger: true,
                shows_feature_detail: false,
            })
        }
        DELETE_WORKSPACE_FORCE => Some(OverlaySpec {
            action: action.into(),
            title: "Eliminar workspace".into(),
            message:
                "El worktree tiene cambios sin commitear. ¿Eliminarlo igualmente? La rama se conservará."
                    .into(),
            confirm_label: "Eliminar".into(),
            cancel_label: "Cancelar".into(),
            danger: true,
            shows_feature_detail: false,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(name: &str) -> OverlayContext {
        OverlayContext {
            name: name.into(),
            ..OverlayContext::default()
        }
    }

    #[test]
    fn mapea_confirmaciones_de_borrado_con_nombre_y_tono_peligro() {
        let repo = overlay_for(REMOVE_REPO, &context("Demo")).unwrap();
        assert_eq!(repo.title, "Quitar repositorio");
        assert!(repo.message.contains("«Demo»"));
        assert_eq!(repo.confirm_label, "Quitar");
        assert!(repo.danger);

        let profile = overlay_for(DELETE_PROFILE, &context("Backend")).unwrap();
        assert_eq!(profile.title, "Borrar perfil");
        assert!(profile.message.contains("«Backend»"));
        assert!(profile.danger);

        let sub = overlay_for(DELETE_SUBPROFILE, &context("Tests")).unwrap();
        assert_eq!(sub.title, "Borrar subperfil");
        assert!(sub.message.contains("«Tests»"));
        assert!(sub.danger);
    }

    #[test]
    fn nombre_vacio_usa_texto_generico() {
        let repo = overlay_for(REMOVE_REPO, &context("  ")).unwrap();
        assert!(repo.message.contains("este elemento"));
        let feature = overlay_for(DELETE_FEATURE, &context("")).unwrap();
        assert_eq!(feature.title, "Eliminar este elemento");
    }

    #[test]
    fn elimina_workspace_con_mensaje_de_worktree_o_carpeta() {
        let adhoc = overlay_for(
            DELETE_WORKSPACE,
            &OverlayContext {
                name: "Demo".into(),
                ..OverlayContext::default()
            },
        )
        .unwrap();
        assert_eq!(adhoc.title, "Eliminar workspace");
        assert!(adhoc.message.contains("«Demo»"));
        assert!(adhoc.message.contains("La carpeta del proyecto no se toca"));
        assert!(adhoc.danger);

        let worktree = overlay_for(
            DELETE_WORKSPACE,
            &OverlayContext {
                name: "WT".into(),
                worktree: true,
                branch: "feat/x".into(),
                ..OverlayContext::default()
            },
        )
        .unwrap();
        assert!(worktree.message.contains("La rama «feat/x» se conserva"));
        let no_branch = overlay_for(
            DELETE_WORKSPACE,
            &OverlayContext {
                name: "WT".into(),
                worktree: true,
                ..OverlayContext::default()
            },
        )
        .unwrap();
        assert!(no_branch.message.contains("La rama «de trabajo» se conserva"));

        let force = overlay_for(DELETE_WORKSPACE_FORCE, &OverlayContext::default()).unwrap();
        assert!(force.message.contains("cambios sin commitear"));
        assert_eq!(force.confirm_label, "Eliminar");
    }

    #[test]
    fn contextos_usa_el_contador_y_es_peligro() {
        let spec = overlay_for(
            DELETE_CONTEXTS,
            &OverlayContext {
                count: 3,
                ..OverlayContext::default()
            },
        )
        .unwrap();
        assert!(spec.message.contains("3 contexto(s)"));
        assert_eq!(spec.confirm_label, "Confirmar borrado");
        assert!(spec.danger);
        assert!(!spec.shows_feature_detail);
    }

    #[test]
    fn sobrescritura_muestra_la_ruta_y_danger() {
        let spec = overlay_for(
            OVERWRITE_SESSION_FILE,
            &OverlayContext {
                path: "/tmp/sesion.json".into(),
                ..OverlayContext::default()
            },
        )
        .unwrap();
        assert_eq!(spec.title, "Sobrescribir archivo");
        assert!(spec.message.contains("/tmp/sesion.json"));
        assert_eq!(spec.confirm_label, "Sobrescribir");
        assert!(spec.danger);

        let sin_ruta = overlay_for(OVERWRITE_SESSION_FILE, &OverlayContext::default()).unwrap();
        assert!(sin_ruta.message.contains("ya existe"));
    }

    #[test]
    fn commit_incluye_aviso_si_lo_hay_y_no_es_peligro() {
        let spec = overlay_for(
            COMMIT_CHANGES,
            &OverlayContext {
                warning: "Falta preparar cambios".into(),
                ..OverlayContext::default()
            },
        )
        .unwrap();
        assert_eq!(spec.title, "Commit incompleto");
        assert!(spec.message.starts_with("Falta preparar cambios\n\n"));
        assert_eq!(spec.confirm_label, "Commitear");
        assert!(!spec.danger);

        let sin_aviso = overlay_for(COMMIT_CHANGES, &OverlayContext::default()).unwrap();
        assert!(sin_aviso.message.contains("cambios sin preparar"));
    }

    #[test]
    fn feature_muestra_detalle_y_permite_forzar() {
        let spec = overlay_for(DELETE_FEATURE, &context("Login")).unwrap();
        assert_eq!(spec.title, "Eliminar «Login»");
        assert_eq!(spec.confirm_label, "Eliminar feature");
        assert!(spec.danger);
        assert!(spec.shows_feature_detail);
    }

    #[test]
    fn race_usa_titulo_mensaje_y_tono_dinamicos() {
        let spec = overlay_for(
            RACE_ACTION,
            &OverlayContext {
                custom_title: "Descartar corrida".into(),
                custom_message: "Se borrará el worktree.".into(),
                danger: true,
                ..OverlayContext::default()
            },
        )
        .unwrap();
        assert_eq!(spec.title, "Descartar corrida");
        assert_eq!(spec.message, "Se borrará el worktree.");
        assert!(spec.danger);

        let fallback = overlay_for(RACE_ACTION, &OverlayContext::default()).unwrap();
        assert_eq!(fallback.title, "Confirmar acción de carrera");
        assert!(fallback.message.contains("carrera"));
    }

    #[test]
    fn accion_desconocida_no_abre_overlay() {
        assert_eq!(overlay_for("no-existe", &OverlayContext::default()), None);
        assert_eq!(overlay_for("", &OverlayContext::default()), None);
    }
}
