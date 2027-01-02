//! Paleta de comandos, atajos y estado de la UI conectados al dominio
//! `core::domain::palette`. La lógica de filtrado, orden y acciones vive en el
//! dominio; aquí se construye el contexto desde la ventana y se mapea a Slint.

use std::collections::{BTreeMap, HashSet};

use slint::Model as _;

use crate::core::domain::palette::{
    HandlerState, PaletteAction, PaletteActionState, PaletteActionWorkspace, PaletteCommand,
    PaletteContext, PaletteWorkspace, ShortcutContext, ShortcutEvent, ShortcutOverrides,
    build_palette_commands, effective_keybindings, effective_shortcut, filter_palette_commands,
    first_enabled_index, format_shortcut, last_enabled_index, move_palette_selection,
    parse_shortcut_overrides,
    resolve_palette_action, resolve_shortcut_in, validate_shortcut,
};
use crate::core::model::AppSettings;
use crate::{AppWindow, PaletteItem};

/// Acciones que la UI Slint sabe ejecutar hoy. El resto del catálogo se ve en
/// la paleta como deshabilitado con su motivo, igual que en la app original.
pub const SUPPORTED_HANDLERS: &[&str] = &[
    "app.about",
    "workspace.create",
    "workspace.settings",
    "workspace.stop",
    "workspace.delete",
    "session.new",
    "session.stop",
    "session.export",
    "session.export-markdown",
    "session.goal",
    "panel.sessions",
    "panel.workspace",
    "panel.files",
    "panel.chat",
    "panel.diff",
    "panel.features",
    "panel.delegations",
    "panel.race",
    "panel.terminal",
    "panel.preview",
    "panel.close",
    "race.launch",
];

/// Handlers del catálogo que no aplican al layout actual de Slint. Se
/// mantienen registrados como deshabilitados con un motivo explícito para que
/// la paleta no los muestre como acciones desconocidas.
pub const DISABLED_HANDLERS: &[(&str, &str)] = &[(
    "panel.toggle",
    "La UI Slint no tiene inspector lateral plegable; usa las pestañas del workspace.",
)];

pub fn supported_handlers() -> BTreeMap<String, HandlerState> {
    let mut handlers: BTreeMap<String, HandlerState> = SUPPORTED_HANDLERS
        .iter()
        .map(|id| {
            (
                (*id).to_string(),
                HandlerState {
                    enabled: true,
                    reason: None,
                },
            )
        })
        .collect();
    for (id, reason) in DISABLED_HANDLERS {
        handlers.insert(
            (*id).to_string(),
            HandlerState {
                enabled: false,
                reason: Some((*reason).to_string()),
            },
        );
    }
    handlers
}

/// Ajusta la disponibilidad de handlers que dependen del estado del chat
/// visible en la ventana (turno en curso y sesión activa).
pub fn restrict_handlers_for_chat(
    context: &mut PaletteContext,
    chat_busy: bool,
    selected_session: &str,
) {
    let has_session = !selected_session.trim().is_empty();
    if let Some(handler) = context.handlers.get_mut("session.stop")
        && !chat_busy
    {
        handler.enabled = false;
        handler.reason = Some("No hay ningún turno en curso.".into());
    }
    for id in ["session.export", "session.export-markdown"] {
        if let Some(handler) = context.handlers.get_mut(id)
            && !has_session
        {
            handler.enabled = false;
            handler.reason = Some("Abre una sesión para poder exportarla.".into());
        }
    }
    if let Some(handler) = context.handlers.get_mut("session.goal")
        && !has_session
    {
        handler.enabled = false;
        handler.reason = Some("Abre una sesión para definir su objetivo.".into());
    }
}

pub fn shortcuts_from_settings(settings: &AppSettings) -> ShortcutOverrides {
    parse_shortcut_overrides(settings.shortcuts.as_deref())
}

/// Construye el contexto de dominio con los workspaces visibles en la ventana.
pub fn build_context(
    workspaces: Vec<PaletteWorkspace>,
    selected_id: Option<String>,
    recent_ids: Vec<String>,
    has_server: bool,
    shortcuts: ShortcutOverrides,
) -> PaletteContext {
    let workspace = selected_id.as_ref().and_then(|id| {
        workspaces
            .iter()
            .find(|workspace| &workspace.id == id)
            .cloned()
    });
    PaletteContext {
        workspace,
        workspaces,
        recent_workspace_ids: recent_ids,
        has_server,
        handlers: supported_handlers(),
        shortcuts,
    }
}

/// Lee el estado actual de la ventana y compone el contexto de la paleta.
pub fn context_from_window(
    app: &AppWindow,
    settings: &AppSettings,
    recent_ids: Vec<String>,
) -> PaletteContext {
    let model = app.get_workspaces();
    let mut workspaces = Vec::new();
    let mut selected_id = None;
    let mut has_server = false;
    let selected_index = app.get_selected_index();
    for index in 0..model.row_count() {
        let Some(item) = model.row_data(index) else {
            continue;
        };
        let workspace = PaletteWorkspace {
            id: item.id.to_string(),
            name: item.name.to_string(),
            detail: Some(item.detail.to_string()),
        };
        if index as i32 == selected_index {
            selected_id = Some(workspace.id.clone());
            has_server = item.active || item.state == "activo";
        }
        workspaces.push(workspace);
    }
    let mut context = build_context(
        workspaces,
        selected_id,
        recent_ids,
        has_server,
        shortcuts_from_settings(settings),
    );
    restrict_handlers_for_chat(
        &mut context,
        app.get_chat_busy(),
        app.get_chat_selected_session().as_str(),
    );
    context
}

pub fn action_state(context: &PaletteContext) -> PaletteActionState {
    PaletteActionState {
        workspaces: context
            .workspaces
            .iter()
            .map(|workspace| PaletteActionWorkspace {
                id: workspace.id.clone(),
            })
            .collect(),
        selected_id: context.workspace.as_ref().map(|workspace| workspace.id.clone()),
        handlers: context
            .handlers
            .iter()
            .filter(|(_, handler)| handler.enabled)
            .map(|(id, _)| id.clone())
            .collect::<HashSet<_>>(),
    }
}

pub fn platform_name() -> &'static str {
    std::env::consts::OS
}

pub fn palette_items(commands: &[PaletteCommand], platform: &str) -> Vec<PaletteItem> {
    commands
        .iter()
        .map(|command| PaletteItem {
            id: command.id.as_str().into(),
            label: command.label.as_str().into(),
            description: if command.enabled {
                command.description.clone().unwrap_or_default()
            } else {
                command
                    .reason
                    .clone()
                    .or_else(|| command.description.clone())
                    .unwrap_or_default()
            }
            .into(),
            group: command.group.label().into(),
            shortcut: command
                .shortcut
                .as_ref()
                .map(|shortcut| format_shortcut(shortcut, platform))
                .unwrap_or_default()
                .into(),
            enabled: command.enabled,
        })
        .collect()
}

/// Estado de la paleta abierta: catálogo completo, filtro visible y selección.
#[derive(Debug, Clone, Default)]
pub struct PaletteState {
    pub context: PaletteContext,
    pub all: Vec<PaletteCommand>,
    pub commands: Vec<PaletteCommand>,
    pub selected: i32,
    pub query: String,
}

impl PaletteState {
    pub fn refresh(&mut self, context: PaletteContext) {
        self.context = context;
        self.all = build_palette_commands(&self.context);
        self.apply_filter();
    }

    pub fn set_context(&mut self, context: PaletteContext) {
        self.context = context;
        self.all = build_palette_commands(&self.context);
        self.apply_filter();
    }

    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_string();
        self.apply_filter();
    }

    pub fn clear(&mut self) {
        self.query.clear();
        self.selected = -1;
    }

    fn apply_filter(&mut self) {
        let previous_id = self
            .commands
            .get(self.selected.max(0) as usize)
            .map(|command| command.id.clone());
        self.commands = filter_palette_commands(&self.all, &self.query);
        let preserved = previous_id.and_then(|id| {
            self.commands
                .iter()
                .position(|command| command.id == id && command.enabled)
                .map(|index| index as i32)
        });
        self.selected = preserved.unwrap_or_else(|| first_enabled_index(&self.commands, 0));
    }

    pub fn move_selection(&mut self, delta: i32) {
        self.selected = move_palette_selection(&self.commands, self.selected, delta);
    }

    pub fn select_first(&mut self) {
        self.selected = first_enabled_index(&self.commands, 0);
    }

    pub fn select_last(&mut self) {
        self.selected = last_enabled_index(&self.commands);
    }

    /// Maneja las teclas de navegación de la paleta; `true` si se consumió.
    pub fn handle_navigation(&mut self, key: &str) -> bool {
        match key {
            "ArrowDown" => self.move_selection(1),
            "ArrowUp" => self.move_selection(-1),
            "Home" => self.select_first(),
            "End" => self.select_last(),
            _ => return false,
        }
        true
    }

    pub fn selected_command(&self) -> Option<&PaletteCommand> {
        self.commands
            .get(self.selected.max(0) as usize)
            .filter(|_| self.selected >= 0)
    }

    pub fn action_for(&self, id: &str) -> PaletteAction {
        resolve_palette_action(id, &action_state(&self.context))
    }

    /// Ejecuta el comando seleccionado si está habilitado.
    pub fn activate_selected(&self) -> Option<PaletteAction> {
        let command = self.selected_command()?;
        if !command.enabled {
            return None;
        }
        let action = self.action_for(&command.id);
        (!matches!(action, PaletteAction::Unknown { .. })).then_some(action)
    }
}

/// Traduce el `text` de un `KeyEvent` de Slint a los nombres de tecla que usa
/// el dominio (`Escape`, `ArrowDown`, `Enter`…).
pub fn key_from_event_text(text: &str) -> String {
    match text {
        "\u{001b}" => "Escape".into(),
        "\n" | "\r" => "Enter".into(),
        "\u{0008}" => "Backspace".into(),
        "\t" => "Tab".into(),
        "\u{f700}" => "ArrowUp".into(),
        "\u{f701}" => "ArrowDown".into(),
        "\u{f702}" => "ArrowLeft".into(),
        "\u{f703}" => "ArrowRight".into(),
        "\u{f729}" => "Home".into(),
        "\u{f72b}" => "End".into(),
        "\u{f72c}" => "PageUp".into(),
        "\u{f72d}" => "PageDown".into(),
        "º" => "`".into(),
        other => other.to_string(),
    }
}

pub fn shortcut_event(
    text: &str,
    control: bool,
    meta: bool,
    shift: bool,
    alt: bool,
) -> ShortcutEvent {
    ShortcutEvent {
        key: key_from_event_text(text),
        code: None,
        ctrl_key: control,
        meta_key: meta,
        shift_key: shift,
        alt_key: alt,
        default_prevented: false,
    }
}

/// Resuelve un atajo con los overrides persistidos.
pub fn shortcut_action(
    event: &ShortcutEvent,
    context: &ShortcutContext,
    overrides: &ShortcutOverrides,
) -> Option<String> {
    let bindings = effective_keybindings(overrides);
    resolve_shortcut_in(event, context, &bindings)
}

/// Acción a ejecutar para un atajo si el catálogo la permite en este contexto.
pub fn action_for_shortcut(context: &PaletteContext, action_id: &str) -> Option<PaletteAction> {
    if action_id == "palette.open" {
        return Some(PaletteAction::OpenPalette);
    }
    if action_id == "panel.close" {
        return Some(PaletteAction::Delegate {
            id: action_id.to_string(),
        });
    }
    let commands = build_palette_commands(context);
    let command = commands.iter().find(|command| command.id == action_id)?;
    if !command.enabled {
        return None;
    }
    let action = resolve_palette_action(action_id, &action_state(context));
    (!matches!(action, PaletteAction::Unknown { .. })).then_some(action)
}

pub fn shortcut_labels(overrides: &ShortcutOverrides, platform: &str) -> Vec<(String, String)> {
    effective_keybindings(overrides)
        .into_iter()
        .filter_map(|binding| {
            let shortcut = binding.shortcut?;
            Some((binding.label, format_shortcut(&shortcut, platform)))
        })
        .collect()
}

/// Etiqueta formateada del atajo efectivo de una acción, vacía si no tiene.
pub fn shortcut_label(id: &str, overrides: &ShortcutOverrides, platform: &str) -> String {
    effective_shortcut(id, overrides)
        .map(|shortcut| format_shortcut(&shortcut, platform))
        .unwrap_or_default()
}

/// Comprueba que el atajo capturado desde la UI sea válido para el dominio.
pub fn shortcut_is_valid(key: &str, control: bool, meta: bool, shift: bool, alt: bool) -> bool {
    let event = shortcut_event(key, control, meta, shift, alt);
    let Some(captured) = crate::core::domain::palette::capture_shortcut(&event) else {
        return false;
    };
    validate_shortcut(&captured).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::palette::{
        Shortcut, effective_shortcut, format_shortcut, parse_shortcut_overrides,
    };

    fn workspace(id: &str, name: &str) -> PaletteWorkspace {
        PaletteWorkspace {
            id: id.into(),
            name: name.into(),
            detail: Some(format!("detalle {id}")),
        }
    }

    fn context(has_server: bool) -> PaletteContext {
        build_context(
            vec![workspace("w1", "Uno"), workspace("w2", "Dos")],
            Some("w1".into()),
            Vec::new(),
            has_server,
            ShortcutOverrides::new(),
        )
    }

    #[test]
    fn mapea_teclas_especiales_de_slint_al_dominio() {
        assert_eq!(key_from_event_text("\u{001b}"), "Escape");
        assert_eq!(key_from_event_text("\n"), "Enter");
        assert_eq!(key_from_event_text("\u{f700}"), "ArrowUp");
        assert_eq!(key_from_event_text("\u{f701}"), "ArrowDown");
        assert_eq!(key_from_event_text("\u{f702}"), "ArrowLeft");
        assert_eq!(key_from_event_text("\u{f703}"), "ArrowRight");
        assert_eq!(key_from_event_text("K"), "K");
        assert_eq!(key_from_event_text("º"), "`");
    }

    #[test]
    fn resuelve_atajos_del_dominio_con_modificadores() {
        let overrides = ShortcutOverrides::new();
        let event = shortcut_event("k", true, false, false, false);
        let action = shortcut_action(&event, &ShortcutContext::default(), &overrides);
        assert_eq!(action.as_deref(), Some("palette.open"));

        let event = shortcut_event("D", true, false, true, false);
        let action = shortcut_action(&event, &ShortcutContext::default(), &overrides);
        assert_eq!(action.as_deref(), Some("panel.diff"));

        let event = shortcut_event("\u{f703}", true, false, false, true);
        let action = shortcut_action(&event, &ShortcutContext::default(), &overrides);
        assert_eq!(action.as_deref(), Some("workspace.next"));

        let event = shortcut_event("\u{001b}", false, false, false, false);
        let action = shortcut_action(&event, &ShortcutContext::default(), &overrides);
        assert_eq!(action.as_deref(), Some("panel.close"));
    }

    #[test]
    fn los_atajos_solo_resuelven_acciones_disponibles_en_el_contexto() {
        let enabled = context(true);
        assert_eq!(
            action_for_shortcut(&enabled, "panel.terminal"),
            Some(PaletteAction::Delegate {
                id: "panel.terminal".into()
            })
        );
        assert_eq!(
            action_for_shortcut(&enabled, "session.new"),
            Some(PaletteAction::Delegate {
                id: "session.new".into()
            })
        );
        assert_eq!(
            action_for_shortcut(&enabled, "panel.close"),
            Some(PaletteAction::Delegate {
                id: "panel.close".into()
            })
        );
        assert!(matches!(
            action_for_shortcut(&enabled, "workspace.next"),
            Some(PaletteAction::Cycle { .. })
        ));

        let stopped = context(false);
        assert_eq!(action_for_shortcut(&stopped, "panel.terminal"), None);
        assert_eq!(action_for_shortcut(&stopped, "session.new"), None);
        assert_eq!(
            action_for_shortcut(&stopped, "workspace.next"),
            Some(PaletteAction::Cycle {
                workspace_id: Some("w2".into()),
                delta: 1
            })
        );

        let empty = build_context(
            Vec::new(),
            None,
            Vec::new(),
            false,
            ShortcutOverrides::new(),
        );
        assert!(action_for_shortcut(&empty, "workspace.next").is_none());
        assert_eq!(
            action_for_shortcut(&empty, "palette.open"),
            Some(PaletteAction::OpenPalette)
        );
    }

    #[test]
    fn respeta_overrides_persistidos_de_atajos() {
        let overrides = parse_shortcut_overrides(Some(
            r#"{"session.new":{"key":"j","mod":true},"panel.diff":null}"#,
        ));
        let event = shortcut_event("j", true, false, false, false);
        assert_eq!(
            shortcut_action(&event, &ShortcutContext::default(), &overrides).as_deref(),
            Some("session.new")
        );
        assert_eq!(effective_shortcut("session.new", &overrides).map(|s| s.key), Some("j".into()));
        assert_eq!(effective_shortcut("panel.diff", &overrides), None);

        let event = shortcut_event("d", true, false, true, false);
        assert_eq!(shortcut_action(&event, &ShortcutContext::default(), &overrides), None);
    }

    #[test]
    fn no_dispara_teclas_sueltas_en_campos_editables_y_paleta_abierta() {
        let overrides = ShortcutOverrides::new();
        let event = shortcut_event("\u{001b}", false, false, false, false);
        let editable = ShortcutContext {
            palette_open: false,
            in_composer: false,
            in_editable: true,
        };
        // Escape es la excepción y sigue funcionando en campos editables.
        assert_eq!(
            shortcut_action(&event, &editable, &overrides).as_deref(),
            Some("panel.close")
        );

        let open = ShortcutContext {
            palette_open: true,
            in_composer: false,
            in_editable: false,
        };
        assert_eq!(shortcut_action(&event, &open, &overrides), None);
    }

    #[test]
    fn valida_atajo_capturado_con_el_dominio() {
        assert!(shortcut_is_valid("k", true, false, false, false));
        assert!(!shortcut_is_valid("k", false, false, false, false));
        assert!(!shortcut_is_valid("Control", true, false, false, false));
    }

    #[test]
    fn filtra_y_ordena_la_paleta_segun_el_dominio() {
        let mut state = PaletteState::default();
        state.refresh(context(true));

        state.set_query("terminal");
        assert_eq!(state.commands.first().map(|c| c.id.as_str()), Some("panel.terminal"));
        assert!(state.selected >= 0);

        state.set_query("archivos");
        assert_eq!(state.commands.first().map(|c| c.id.as_str()), Some("panel.files"));

        state.set_query("parar turno");
        assert_eq!(state.commands.first().map(|c| c.id.as_str()), Some("session.stop"));
        assert!(
            state.selected >= 0,
            "session.stop está soportado; el contexto de ventana lo restringe a turno en curso"
        );

        state.set_query("");
        assert!(state.commands.len() >= SUPPORTED_HANDLERS.len());
        let first_group = state.commands[0].group.index();
        assert!(state.commands.iter().all(|c| c.group.index() >= first_group));
    }

    #[test]
    fn deshabilita_acciones_sin_workspace_o_servidor_con_motivo() {
        let mut state = PaletteState::default();
        state.refresh(context(false));
        state.set_query("terminal");
        let command = state.commands.first().expect("terminal visible");
        assert!(!command.enabled);
        assert!(command.reason.as_deref().is_some_and(|reason| reason.contains("Arranca")));
        assert_eq!(state.selected, -1);

        let mut no_workspace = PaletteState::default();
        no_workspace.refresh(build_context(
            Vec::new(),
            None,
            Vec::new(),
            false,
            ShortcutOverrides::new(),
        ));
        no_workspace.set_query("chat");
        let command = no_workspace.commands.first().expect("chat visible");
        assert!(!command.enabled);
        assert!(command.reason.as_deref().is_some_and(|reason| reason.contains("Selecciona")));
    }

    #[test]
    fn navegacion_salta_deshabilitadas_y_conserva_seleccion_al_filtrar() {
        let mut state = PaletteState::default();
        state.refresh(context(true));
        state.set_query("workspace");
        let selected_id = state.selected_command().unwrap().id.clone();
        assert!(state.selected >= 0);
        state.move_selection(1);
        let next = state.selected_command().unwrap().id.clone();
        assert_ne!(next, selected_id);

        state.set_query("workspace");
        assert_eq!(state.selected_command().unwrap().id, next);
        assert!(state.handle_navigation("Home"));
        assert_eq!(state.selected, first_enabled_index(&state.commands, 0));
        assert!(state.handle_navigation("End"));
        assert_eq!(state.selected, last_enabled_index(&state.commands));
        assert!(state.handle_navigation("ArrowDown"));
        assert!(state.selected >= 0);
        assert!(!state.handle_navigation("x"));
    }

    #[test]
    fn activa_acciones_de_navegacion_y_delega_las_de_la_ui() {
        let mut state = PaletteState::default();
        state.refresh(context(true));

        state.set_query("siguiente");
        let action = state.activate_selected().expect("workspace.next");
        assert_eq!(
            action,
            PaletteAction::Cycle {
                workspace_id: Some("w2".into()),
                delta: 1
            }
        );

        state.set_query("terminal");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Delegate {
                id: "panel.terminal".into()
            })
        );

        state.set_query("nueva sesión");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Delegate {
                id: "session.new".into()
            })
        );

        state.set_query("ir a dos");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Select {
                workspace_id: "w2".into()
            })
        );

        let mut no_server = PaletteState::default();
        no_server.refresh(context(false));
        no_server.set_query("terminal");
        assert_eq!(no_server.activate_selected(), None);
    }

    #[test]
    fn mapea_items_para_slint_con_grupo_atajo_y_motivo() {
        let mut state = PaletteState::default();
        state.refresh(context(false));
        state.set_query("terminal");
        let items = palette_items(&state.commands, "linux");
        let item = &items[0];
        assert_eq!(item.id, "panel.terminal");
        assert_eq!(item.group, "Paneles");
        assert_eq!(item.shortcut, "Ctrl+`");
        assert!(!item.enabled);
        assert!(item.description.contains("Arranca"));

        let mut enabled = PaletteState::default();
        enabled.refresh(context(true));
        enabled.set_query("nueva sesión");
        let items = palette_items(&enabled.commands, "linux");
        assert_eq!(items[0].id, "session.new");
        assert_eq!(items[0].group, "Sesión");
        assert_eq!(items[0].shortcut, "Ctrl+N");
        assert!(items[0].enabled);
    }

    #[test]
    fn expone_lista_de_atajos_efectivos_para_ajustes() {
        let labels = shortcut_labels(&ShortcutOverrides::new(), "linux");
        assert!(labels.iter().any(|(label, keys)| {
            label == "Abrir la paleta de comandos" && keys == "Ctrl+K"
        }));
        assert!(labels.iter().any(|(_, keys)| keys == "Ctrl+Shift+D"));
        let labels = shortcut_labels(&ShortcutOverrides::new(), "macos");
        assert!(labels.iter().any(|(_, keys)| keys == "⌘K"));
    }

    #[test]
    fn acerca_de_esta_en_la_paleta_y_delega_en_la_ui() {
        let mut state = PaletteState::default();
        state.refresh(context(true));
        state.set_query("acerca de");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Delegate {
                id: "app.about".into()
            })
        );
    }

    #[test]
    fn registra_los_handlers_de_p4_y_deshabilita_el_toggle_con_motivo() {
        for id in [
            "workspace.create",
            "workspace.delete",
            "session.export",
            "session.export-markdown",
            "session.goal",
            "session.stop",
            "panel.sessions",
        ] {
            assert!(
                supported_handlers().get(id).is_some_and(|handler| handler.enabled),
                "falta el handler {id}"
            );
            assert!(SUPPORTED_HANDLERS.contains(&id), "{id} no está en SUPPORTED_HANDLERS");
        }
        let toggle = supported_handlers().remove("panel.toggle").expect("panel.toggle");
        assert!(!toggle.enabled);
        assert!(toggle.reason.as_deref().is_some_and(|reason| reason.contains("inspector")));

        let mut state = PaletteState::default();
        state.refresh(context(true));
        state.set_query("inspector");
        let command = state.commands.first().expect("panel.toggle visible");
        assert_eq!(command.id, "panel.toggle");
        assert!(!command.enabled);
        assert!(command.reason.as_deref().is_some_and(|reason| reason.contains("pestañas")));

        state.set_query("eliminar workspace");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Delegate {
                id: "workspace.delete".into()
            })
        );
        state.set_query("exportar la sesión activa");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Delegate {
                id: "session.export".into()
            })
        );
        state.set_query("markdown");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Delegate {
                id: "session.export-markdown".into()
            })
        );
        state.set_query("objetivo");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Delegate {
                id: "session.goal".into()
            })
        );
        state.set_query("parar turno");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Delegate {
                id: "session.stop".into()
            })
        );
        state.set_query("sesiones en la barra");
        assert_eq!(
            state.activate_selected(),
            Some(PaletteAction::Delegate {
                id: "panel.sessions".into()
            })
        );
    }

    #[test]
    fn restringe_exportar_objetivo_y_parar_segun_el_chat_visible() {
        let mut ctx = context(true);
        restrict_handlers_for_chat(&mut ctx, false, "");
        for (id, needle) in [
            ("session.stop", "turno en curso"),
            ("session.export", "Abre una sesión"),
            ("session.export-markdown", "Abre una sesión"),
            ("session.goal", "definir su objetivo"),
        ] {
            let handler = ctx.handlers.get(id).expect(id);
            assert!(!handler.enabled, "{id}");
            assert!(
                handler
                    .reason
                    .as_deref()
                    .is_some_and(|reason| reason.contains(needle)),
                "{id}: {:?}",
                handler.reason
            );
        }
        let commands = build_palette_commands(&ctx);
        let stop = commands.iter().find(|c| c.id == "session.stop").unwrap();
        assert!(!stop.enabled);
        assert!(stop.reason.as_deref().is_some_and(|reason| reason.contains("turno")));

        let mut active = context(true);
        restrict_handlers_for_chat(&mut active, true, "s1");
        let commands = build_palette_commands(&active);
        for id in [
            "session.stop",
            "session.export",
            "session.export-markdown",
            "session.goal",
        ] {
            assert!(
                commands.iter().find(|c| c.id == id).is_some_and(|c| c.enabled),
                "{id}"
            );
        }
    }

    #[test]
    fn atajo_de_parar_turno_solo_resuelve_con_handler_disponible() {
        let mut busy = context(true);
        restrict_handlers_for_chat(&mut busy, true, "s1");
        assert_eq!(
            action_for_shortcut(&busy, "session.stop"),
            Some(PaletteAction::Delegate {
                id: "session.stop".into()
            })
        );
        let mut idle = context(true);
        restrict_handlers_for_chat(&mut idle, false, "s1");
        assert_eq!(action_for_shortcut(&idle, "session.stop"), None);

        let overrides = ShortcutOverrides::new();
        let event = shortcut_event(".", true, false, false, false);
        assert_eq!(
            shortcut_action(&event, &ShortcutContext::default(), &overrides).as_deref(),
            Some("session.stop")
        );
    }

    #[test]
    fn formato_de_atajo_se_conserva_al_serializar() {
        let shortcut = Shortcut {
            key: "k".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert_eq!(format_shortcut(&shortcut, "linux"), "Ctrl+K");
    }
}
