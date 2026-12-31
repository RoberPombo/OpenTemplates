//! Despacho de las acciones de la paleta, portado de
//! `OpenConfApp/src/domain/palette/actions.ts`.
//!
//! Recibe el id de la acción y un retrato del estado (workspaces, selección y
//! handlers montados) y devuelve qué debe ejecutar la vista. La decisión es
//! pura: la presentación solo llama a `select`, abre un diálogo o delega en el
//! handler registrado.

use std::collections::HashSet;

use crate::core::domain::workspace::navigation::cycle_workspace_index;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteAction {
    Create,
    Select {
        workspace_id: String,
    },
    /// `workspace_id` es `None` cuando no hay a qué cambiar (menos de dos).
    Cycle {
        workspace_id: Option<String>,
        delta: i32,
    },
    OpenPalette,
    Delegate {
        id: String,
    },
    Unknown {
        id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteActionWorkspace {
    pub id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaletteActionState {
    /// Workspaces existentes, en el orden en que se navega entre ellos.
    pub workspaces: Vec<PaletteActionWorkspace>,
    pub selected_id: Option<String>,
    /// Handlers montados ahora mismo, por id de acción.
    pub handlers: HashSet<String>,
}

const SELECT_PREFIX: &str = "workspace.select:";

fn cycle(id: &str, state: &PaletteActionState) -> PaletteAction {
    let delta = if id == "workspace.next" { 1 } else { -1 };
    if state.workspaces.len() < 2 {
        return PaletteAction::Cycle {
            workspace_id: None,
            delta,
        };
    }

    let current = state
        .selected_id
        .as_deref()
        .and_then(|selected| {
            state
                .workspaces
                .iter()
                .position(|workspace| workspace.id == selected)
        })
        .map(|index| index as i32)
        .unwrap_or(-1);
    let index = cycle_workspace_index(current, state.workspaces.len() as i32, delta);
    PaletteAction::Cycle {
        workspace_id: if index < 0 {
            None
        } else {
            state
                .workspaces
                .get(index as usize)
                .map(|workspace| workspace.id.clone())
        },
        delta,
    }
}

/// Resuelve el id de una acción de paleta o atajo a la operación a ejecutar.
pub fn resolve_palette_action(id: &str, state: &PaletteActionState) -> PaletteAction {
    if id == "workspace.create" {
        return PaletteAction::Create;
    }

    if id == "workspace.next" || id == "workspace.previous" {
        return cycle(id, state);
    }

    if let Some(workspace_id) = id.strip_prefix(SELECT_PREFIX) {
        let exists = state
            .workspaces
            .iter()
            .any(|workspace| workspace.id == workspace_id);
        return if exists {
            PaletteAction::Select {
                workspace_id: workspace_id.to_string(),
            }
        } else {
            PaletteAction::Unknown { id: id.to_string() }
        };
    }

    if id == "palette.open" {
        return PaletteAction::OpenPalette;
    }

    if state.handlers.contains(id) {
        return PaletteAction::Delegate { id: id.to_string() };
    }

    PaletteAction::Unknown { id: id.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> PaletteActionState {
        PaletteActionState {
            workspaces: vec![
                PaletteActionWorkspace { id: "w1".into() },
                PaletteActionWorkspace { id: "w2".into() },
                PaletteActionWorkspace { id: "w3".into() },
            ],
            selected_id: Some("w2".into()),
            handlers: HashSet::new(),
        }
    }

    #[test]
    fn siguiente_y_anterior_giran_sobre_el_workspace_seleccionado() {
        assert_eq!(
            resolve_palette_action("workspace.next", &state()),
            PaletteAction::Cycle {
                workspace_id: Some("w3".into()),
                delta: 1
            }
        );
        assert_eq!(
            resolve_palette_action("workspace.previous", &state()),
            PaletteAction::Cycle {
                workspace_id: Some("w1".into()),
                delta: -1
            }
        );
        assert_eq!(
            resolve_palette_action(
                "workspace.next",
                &PaletteActionState {
                    selected_id: Some("w3".into()),
                    ..state()
                }
            ),
            PaletteAction::Cycle {
                workspace_id: Some("w1".into()),
                delta: 1
            }
        );
    }

    #[test]
    fn sin_seleccion_siguiente_empieza_por_el_primero_y_anterior_por_el_ultimo() {
        let no_selection = PaletteActionState {
            selected_id: None,
            ..state()
        };
        assert_eq!(
            resolve_palette_action("workspace.next", &no_selection),
            PaletteAction::Cycle {
                workspace_id: Some("w1".into()),
                delta: 1
            }
        );
        assert_eq!(
            resolve_palette_action("workspace.previous", &no_selection),
            PaletteAction::Cycle {
                workspace_id: Some("w3".into()),
                delta: -1
            }
        );
    }

    #[test]
    fn con_menos_de_dos_workspaces_no_hay_a_donde_cambiar() {
        let single = PaletteActionState {
            workspaces: vec![PaletteActionWorkspace { id: "w1".into() }],
            selected_id: Some("w1".into()),
            handlers: HashSet::new(),
        };
        assert_eq!(
            resolve_palette_action("workspace.next", &single),
            PaletteAction::Cycle {
                workspace_id: None,
                delta: 1
            }
        );
        let empty = PaletteActionState {
            workspaces: Vec::new(),
            selected_id: None,
            handlers: HashSet::new(),
        };
        assert_eq!(
            resolve_palette_action("workspace.next", &empty),
            PaletteAction::Cycle {
                workspace_id: None,
                delta: 1
            }
        );
    }

    #[test]
    fn seleccion_con_id_existente_selecciona() {
        assert_eq!(
            resolve_palette_action("workspace.select:w3", &state()),
            PaletteAction::Select {
                workspace_id: "w3".into()
            }
        );
    }

    #[test]
    fn seleccion_con_id_inexistente_es_desconocida() {
        assert_eq!(
            resolve_palette_action("workspace.select:fantasma", &state()),
            PaletteAction::Unknown {
                id: "workspace.select:fantasma".into()
            }
        );
        assert_eq!(
            resolve_palette_action("workspace.select:", &state()),
            PaletteAction::Unknown {
                id: "workspace.select:".into()
            }
        );
    }

    #[test]
    fn crear_y_abrir_la_paleta_no_necesitan_navegacion() {
        assert_eq!(
            resolve_palette_action("workspace.create", &state()),
            PaletteAction::Create
        );
        assert_eq!(
            resolve_palette_action("palette.open", &state()),
            PaletteAction::OpenPalette
        );
    }

    #[test]
    fn delega_solo_en_handlers_registrados() {
        let mut handlers = HashSet::new();
        handlers.insert("panel.terminal".into());
        assert_eq!(
            resolve_palette_action(
                "panel.terminal",
                &PaletteActionState {
                    handlers,
                    ..state()
                }
            ),
            PaletteAction::Delegate {
                id: "panel.terminal".into()
            }
        );
        assert_eq!(
            resolve_palette_action("panel.terminal", &state()),
            PaletteAction::Unknown {
                id: "panel.terminal".into()
            }
        );
        assert_eq!(
            resolve_palette_action("accion.inventada", &state()),
            PaletteAction::Unknown {
                id: "accion.inventada".into()
            }
        );
    }

    #[test]
    fn seleccion_sin_id_seleccionado_tambien_empieza_por_el_primero() {
        let unknown_selection = PaletteActionState {
            selected_id: Some("fantasma".into()),
            ..state()
        };
        assert_eq!(
            resolve_palette_action("workspace.next", &unknown_selection),
            PaletteAction::Cycle {
                workspace_id: Some("w1".into()),
                delta: 1
            }
        );
        assert_eq!(
            resolve_palette_action("workspace.previous", &unknown_selection),
            PaletteAction::Cycle {
                workspace_id: Some("w3".into()),
                delta: -1
            }
        );
    }

    #[test]
    fn anterior_con_menos_de_dos_workspaces_conserva_delta_negativo() {
        let empty = PaletteActionState::default();
        assert_eq!(
            resolve_palette_action("workspace.previous", &empty),
            PaletteAction::Cycle {
                workspace_id: None,
                delta: -1
            }
        );
    }
}
