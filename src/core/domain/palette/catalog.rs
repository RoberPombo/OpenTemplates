//! Catálogo declarativo de la paleta de comandos, portado de
//! `OpenConfApp/src/domain/palette/catalog.ts`.
//!
//! No conoce React ni los componentes: recibe un retrato del estado
//! (workspace activo, servidor, handlers registrados) y devuelve las acciones
//! con su disponibilidad. La presentación solo pinta y ejecuta.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use crate::core::domain::palette::keybindings::{Shortcut, ShortcutOverrides, effective_shortcut};
use crate::core::domain::shared::paths::strip_diacritics;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteGroup {
    Workspace,
    Sesion,
    Paneles,
    Arena,
    IrA,
}

impl PaletteGroup {
    pub const ALL: [PaletteGroup; 5] = [
        PaletteGroup::Workspace,
        PaletteGroup::Sesion,
        PaletteGroup::Paneles,
        PaletteGroup::Arena,
        PaletteGroup::IrA,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PaletteGroup::Workspace => "Workspace",
            PaletteGroup::Sesion => "Sesión",
            PaletteGroup::Paneles => "Paneles",
            PaletteGroup::Arena => "Arena",
            PaletteGroup::IrA => "Ir a",
        }
    }

    pub fn index(self) -> usize {
        match self {
            PaletteGroup::Workspace => 0,
            PaletteGroup::Sesion => 1,
            PaletteGroup::Paneles => 2,
            PaletteGroup::Arena => 3,
            PaletteGroup::IrA => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteCommand {
    pub id: String,
    pub label: String,
    pub description: Option<String>,
    pub group: PaletteGroup,
    pub keywords: Vec<String>,
    pub shortcut: Option<Shortcut>,
    pub enabled: bool,
    /// Motivo visible cuando la acción no se puede ejecutar.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteWorkspace {
    pub id: String,
    pub name: String,
    pub detail: Option<String>,
}

/// Estado que publica el registro de handlers montados en la UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerState {
    pub enabled: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct PaletteContext {
    pub workspace: Option<PaletteWorkspace>,
    pub workspaces: Vec<PaletteWorkspace>,
    /// Ids de workspaces visitados, del más reciente al más antiguo.
    pub recent_workspace_ids: Vec<String>,
    pub has_server: bool,
    /// Handlers registrados ahora mismo, por id de acción.
    pub handlers: BTreeMap<String, HandlerState>,
    /// Overrides de atajos del usuario; sin ellos se usan los del catálogo.
    pub shortcuts: ShortcutOverrides,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Requirement {
    Always,
    Workspace,
    Server,
}

struct Definition {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    group: PaletteGroup,
    keywords: &'static [&'static str],
    requires: Requirement,
    /// La acción la ejecuta un componente montado y debe estar registrada.
    handler: bool,
}

const DEFINITIONS: &[Definition] = &[
    Definition {
        id: "workspace.create",
        label: "Nuevo workspace",
        description: "Crear un workspace desde un repositorio y un perfil.",
        group: PaletteGroup::Workspace,
        keywords: &["crear", "nuevo", "repositorio", "perfil", "wizard"],
        requires: Requirement::Always,
        handler: false,
    },
    Definition {
        id: "workspace.next",
        label: "Workspace siguiente",
        description: "Cambiar al siguiente workspace de la lista.",
        group: PaletteGroup::Workspace,
        keywords: &["siguiente", "cambiar", "navegar", "workspace"],
        requires: Requirement::Always,
        handler: false,
    },
    Definition {
        id: "workspace.previous",
        label: "Workspace anterior",
        description: "Cambiar al workspace anterior de la lista.",
        group: PaletteGroup::Workspace,
        keywords: &["anterior", "previo", "cambiar", "navegar", "workspace"],
        requires: Requirement::Always,
        handler: false,
    },
    Definition {
        id: "workspace.settings",
        label: "Ajustes del workspace",
        description: "Revisar perfil, MCPs, skills, modelo y presupuesto.",
        group: PaletteGroup::Workspace,
        keywords: &[
            "ajustes",
            "configurar",
            "configuración",
            "preferencias",
            "mcps",
            "skills",
        ],
        requires: Requirement::Workspace,
        handler: true,
    },
    Definition {
        id: "app.about",
        label: "Acerca de OpenTemplates",
        description: "Ver la versión de la app y la atribución de licencia de Slint.",
        group: PaletteGroup::Workspace,
        keywords: &["acerca", "about", "version", "licencia", "slint"],
        requires: Requirement::Always,
        handler: true,
    },
    Definition {
        id: "workspace.stop",
        label: "Parar el workspace",
        description: "Detener el servidor del workspace activo y sus terminales.",
        group: PaletteGroup::Workspace,
        keywords: &["parar", "detener", "workspace", "servidor", "stop"],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "workspace.delete",
        label: "Eliminar el workspace",
        description: "Quitar el workspace activo y limpiar su worktree si lo tiene.",
        group: PaletteGroup::Workspace,
        keywords: &["eliminar", "borrar", "quitar", "workspace", "delete"],
        requires: Requirement::Workspace,
        handler: true,
    },
    Definition {
        id: "session.new",
        label: "Nueva sesión",
        description: "Empezar una conversación nueva en este workspace.",
        group: PaletteGroup::Sesion,
        keywords: &["nueva", "conversación", "chat", "sesión", "limpiar"],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "session.stop",
        label: "Parar el turno",
        description: "Interrumpir el turno que el agente tiene en curso.",
        group: PaletteGroup::Sesion,
        keywords: &["parar", "detener", "interrumpir", "cancelar", "stop"],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "session.export",
        label: "Exportar la sesión activa",
        description: "Guardar la sesión en un archivo JSON saneado para compartirla.",
        group: PaletteGroup::Sesion,
        keywords: &["exportar", "guardar", "compartir", "json", "sesión"],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "session.export-markdown",
        label: "Exportar la sesión como Markdown",
        description: "Guardar la sesión en un archivo Markdown saneado para leerla o compartirla.",
        group: PaletteGroup::Sesion,
        keywords: &[
            "exportar",
            "markdown",
            "md",
            "guardar",
            "compartir",
            "sesión",
        ],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "session.goal",
        label: "Definir el objetivo",
        description: "Fijar o editar el objetivo persistente de la sesión.",
        group: PaletteGroup::Sesion,
        keywords: &["objetivo", "meta", "goal", "criterio", "turnos"],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "panel.toggle",
        label: "Panel del workspace",
        description: "Mostrar u ocultar el inspector lateral.",
        group: PaletteGroup::Paneles,
        keywords: &[
            "panel",
            "inspector",
            "resumen",
            "lateral",
            "mostrar",
            "ocultar",
        ],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "panel.sessions",
        label: "Mostrar sesiones en la barra lateral",
        description: "Desplegar o plegar el historial de sesiones del workspace.",
        group: PaletteGroup::Paneles,
        keywords: &["sesiones", "historial", "lista", "panel", "desplegar"],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "panel.diff",
        label: "Diff y cambios",
        description: "Abrir o cerrar el panel de cambios del agente y del árbol de trabajo.",
        group: PaletteGroup::Paneles,
        keywords: &["diff", "cambios", "git", "ficheros", "revisar"],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "panel.terminal",
        label: "Terminal del workspace",
        description: "Abrir o cerrar el terminal dentro del workspace.",
        group: PaletteGroup::Paneles,
        keywords: &["terminal", "shell", "pty", "consola", "comandos"],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "panel.preview",
        label: "Vista previa de la app",
        description: "Abrir la aplicación en marcha en un dock, con tamaños de dispositivo.",
        group: PaletteGroup::Paneles,
        keywords: &[
            "vista",
            "preview",
            "app",
            "navegador",
            "recargar",
            "dispositivo",
        ],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "panel.workspace",
        label: "Vista del workspace",
        description: "Ir a la pestaña principal del workspace y sus repositorios.",
        group: PaletteGroup::Paneles,
        keywords: &["workspace", "inicio", "repositorios", "vista", "principal"],
        requires: Requirement::Workspace,
        handler: true,
    },
    Definition {
        id: "panel.files",
        label: "Archivos de sesión",
        description: "Importar o exportar archivos de sesión (.json / .md).",
        group: PaletteGroup::Paneles,
        keywords: &["archivos", "ficheros", "sesión", "importar", "exportar"],
        requires: Requirement::Workspace,
        handler: true,
    },
    Definition {
        id: "panel.chat",
        label: "Chat del workspace",
        description: "Abrir las sesiones y la conversación del workspace.",
        group: PaletteGroup::Paneles,
        keywords: &["chat", "conversación", "sesiones", "mensajes", "vista"],
        requires: Requirement::Workspace,
        handler: true,
    },
    Definition {
        id: "panel.features",
        label: "Features del workspace",
        description: "Abrir el listado y editor de features.",
        group: PaletteGroup::Paneles,
        keywords: &["features", "vista", "editor", "artefactos"],
        requires: Requirement::Workspace,
        handler: true,
    },
    Definition {
        id: "panel.delegations",
        label: "Delegaciones",
        description: "Abrir el panel de delegaciones y subagentes del workspace.",
        group: PaletteGroup::Paneles,
        keywords: &["delegaciones", "subagentes", "agentes", "vista"],
        requires: Requirement::Workspace,
        handler: true,
    },
    Definition {
        id: "panel.race",
        label: "Arena multi-run",
        description: "Abrir el panel de carreras de modelos.",
        group: PaletteGroup::Arena,
        keywords: &["race", "arena", "vista", "panel"],
        requires: Requirement::Workspace,
        handler: true,
    },
    Definition {
        id: "panel.close",
        label: "Cerrar panel o dock activo",
        description: "Cerrar el terminal, las sesiones o el inspector, en ese orden.",
        group: PaletteGroup::Paneles,
        keywords: &["cerrar", "ocultar", "escape", "dock", "panel"],
        requires: Requirement::Server,
        handler: true,
    },
    Definition {
        id: "race.launch",
        label: "Lanzar arena multi-run",
        description: "Enviar el mismo encargo a varios modelos y comparar resultados.",
        group: PaletteGroup::Arena,
        keywords: &[
            "arena", "carrera", "race", "modelos", "comparar", "multi", "run",
        ],
        requires: Requirement::Server,
        handler: true,
    },
];

struct Availability {
    enabled: bool,
    reason: Option<String>,
}

fn base_availability(definition: &Definition, context: &PaletteContext) -> Availability {
    if definition.id == "workspace.next" || definition.id == "workspace.previous" {
        let enabled = context.workspaces.len() > 1;
        return Availability {
            enabled,
            reason: if enabled {
                None
            } else {
                Some("Hace falta más de un workspace.".into())
            },
        };
    }
    if definition.requires == Requirement::Always {
        return Availability {
            enabled: true,
            reason: None,
        };
    }
    if context.workspace.is_none() {
        return Availability {
            enabled: false,
            reason: Some("Selecciona un workspace.".into()),
        };
    }
    if definition.requires == Requirement::Server && !context.has_server {
        return Availability {
            enabled: false,
            reason: Some("Arranca el workspace para usar esta acción.".into()),
        };
    }
    Availability {
        enabled: true,
        reason: None,
    }
}

fn build_from_definition(definition: &Definition, context: &PaletteContext) -> PaletteCommand {
    let base = base_availability(definition, context);
    let mut enabled = base.enabled;
    let mut reason = base.reason;

    if definition.handler {
        match context.handlers.get(definition.id) {
            None => {
                enabled = false;
                reason = reason.or(Some("Abre el workspace para usar esta acción.".into()));
            }
            Some(handler) if !handler.enabled => {
                enabled = false;
                reason = handler
                    .reason
                    .clone()
                    .or(Some("No disponible ahora.".into()));
            }
            Some(_) => {}
        }
    }

    PaletteCommand {
        id: definition.id.to_string(),
        label: definition.label.to_string(),
        description: Some(definition.description.to_string()),
        group: definition.group,
        keywords: definition
            .keywords
            .iter()
            .map(|keyword| (*keyword).to_string())
            .collect(),
        shortcut: effective_shortcut(definition.id, &context.shortcuts),
        enabled,
        reason,
    }
}

fn ordered_workspaces(context: &PaletteContext) -> Vec<&PaletteWorkspace> {
    let by_id: HashMap<&str, &PaletteWorkspace> = context
        .workspaces
        .iter()
        .map(|workspace| (workspace.id.as_str(), workspace))
        .collect();
    let mut ordered = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for id in &context.recent_workspace_ids {
        if let Some(workspace) = by_id.get(id.as_str()) {
            if seen.insert(workspace.id.as_str()) {
                ordered.push(*workspace);
            }
        }
    }
    for workspace in &context.workspaces {
        if seen.insert(workspace.id.as_str()) {
            ordered.push(workspace);
        }
    }
    ordered
}

fn workspace_commands(context: &PaletteContext) -> Vec<PaletteCommand> {
    ordered_workspaces(context)
        .into_iter()
        .map(|workspace| {
            let active = context
                .workspace
                .as_ref()
                .is_some_and(|current| current.id == workspace.id);
            PaletteCommand {
                id: format!("workspace.select:{}", workspace.id),
                label: if active {
                    format!("Ir a {} (actual)", workspace.name)
                } else {
                    format!("Ir a {}", workspace.name)
                },
                description: Some(
                    workspace
                        .detail
                        .clone()
                        .unwrap_or_else(|| "Cambiar a este workspace.".into()),
                ),
                group: PaletteGroup::IrA,
                keywords: vec![
                    "ir".into(),
                    "cambiar".into(),
                    "workspace".into(),
                    workspace.name.clone(),
                ],
                shortcut: None,
                enabled: !active,
                reason: if active {
                    Some("Ya estás en este workspace.".into())
                } else {
                    None
                },
            }
        })
        .collect()
}

/// Entrada del catálogo plano para Ajustes → Comandos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteCatalogEntry {
    pub id: String,
    pub label: String,
    pub description: String,
    pub group: PaletteGroup,
    pub keywords: Vec<String>,
}

pub static PALETTE_CATALOG: LazyLock<Vec<PaletteCatalogEntry>> = LazyLock::new(|| {
    DEFINITIONS
        .iter()
        .map(|definition| PaletteCatalogEntry {
            id: definition.id.to_string(),
            label: definition.label.to_string(),
            description: definition.description.to_string(),
            group: definition.group,
            keywords: definition
                .keywords
                .iter()
                .map(|keyword| (*keyword).to_string())
                .collect(),
        })
        .collect()
});

/// Catálogo completo, en orden de grupos y con los workspaces al final.
pub fn build_palette_commands(context: &PaletteContext) -> Vec<PaletteCommand> {
    let mut commands: Vec<PaletteCommand> = DEFINITIONS
        .iter()
        .map(|definition| build_from_definition(definition, context))
        .chain(workspace_commands(context))
        .collect();
    commands.sort_by_key(|command| command.group.index());
    commands
}

fn normalize(value: &str) -> String {
    value
        .chars()
        .filter_map(strip_diacritics)
        .flat_map(char::to_lowercase)
        .collect()
}

fn score_token(token: &str, label: &str, words: &[&str], keywords: &[String]) -> i32 {
    if label == token {
        return 1000;
    }
    if label.starts_with(token) {
        return 420;
    }
    if words.iter().any(|word| word.starts_with(token)) {
        return 320;
    }
    if keywords.iter().any(|keyword| keyword.starts_with(token)) {
        return 240;
    }
    if label.contains(token) {
        return 140;
    }
    if keywords.iter().any(|keyword| keyword.contains(token)) {
        return 90;
    }
    0
}

/// Búsqueda incremental: cada palabra de la consulta debe coincidir con la
/// etiqueta o las palabras clave. Premia prefijos y coincidencia al inicio.
pub fn filter_palette_commands(
    commands: &[PaletteCommand],
    query: &str,
) -> Vec<PaletteCommand> {
    let normalized = normalize(query.trim());
    if normalized.is_empty() {
        return commands.to_vec();
    }
    let tokens: Vec<&str> = normalized.split_whitespace().filter(|t| !t.is_empty()).collect();

    let mut scored: Vec<(i32, usize, &PaletteCommand)> = commands
        .iter()
        .enumerate()
        .filter_map(|(index, command)| {
            let label = normalize(&command.label);
            let words: Vec<&str> = label
                .split(|ch: char| !ch.is_ascii_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect();
            let keywords: Vec<String> = command.keywords.iter().map(|k| normalize(k)).collect();
            let mut score = 0i32;
            for token in &tokens {
                let token_score = score_token(token, &label, &words, &keywords);
                if token_score == 0 {
                    return None;
                }
                score += token_score;
            }
            if label == normalized {
                score += 600;
            } else if label.starts_with(&normalized) {
                score += 200;
            }
            (score > 0).then_some((score, index, command))
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, command)| command.clone()).collect()
}

/// Primer índice habilitado desde `from`; -1 si no hay ninguno.
pub fn first_enabled_index(commands: &[PaletteCommand], from: i32) -> i32 {
    if commands.is_empty() {
        return -1;
    }
    let len = commands.len() as i32;
    for offset in 0..len {
        let index = (from + offset).rem_euclid(len) as usize;
        if commands[index].enabled {
            return index as i32;
        }
    }
    -1
}

/// Último índice habilitado del catálogo; -1 si no hay ninguno.
pub fn last_enabled_index(commands: &[PaletteCommand]) -> i32 {
    for index in (0..commands.len()).rev() {
        if commands[index].enabled {
            return index as i32;
        }
    }
    -1
}

/// Mueve la selección saltando acciones deshabilitadas, con vueltas.
pub fn move_palette_selection(commands: &[PaletteCommand], current: i32, delta: i32) -> i32 {
    if commands.is_empty() {
        return -1;
    }
    let len = commands.len() as i32;
    let start = if current < 0 { 0 } else { current };
    for offset in 1..=len {
        let index = ((start + delta * offset).rem_euclid(len)) as usize;
        if commands[index].enabled {
            return index as i32;
        }
    }
    if current >= 0
        && (current as usize) < commands.len()
        && commands[current as usize].enabled
    {
        current
    } else {
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::palette::keybindings::Shortcut;

    const ALL_HANDLERS: &[&str] = &[
        "app.about",
        "workspace.settings",
        "workspace.stop",
        "workspace.delete",
        "session.new",
        "session.stop",
        "session.export",
        "session.export-markdown",
        "session.goal",
        "panel.toggle",
        "panel.sessions",
        "panel.diff",
        "panel.terminal",
        "panel.preview",
        "panel.workspace",
        "panel.files",
        "panel.chat",
        "panel.features",
        "panel.delegations",
        "panel.race",
        "panel.close",
        "race.launch",
    ];

    fn workspace(id: &str, name: &str) -> PaletteWorkspace {
        PaletteWorkspace {
            id: id.into(),
            name: name.into(),
            detail: None,
        }
    }

    fn all_handlers() -> BTreeMap<String, HandlerState> {
        ALL_HANDLERS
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
            .collect()
    }

    fn context() -> PaletteContext {
        PaletteContext {
            workspace: Some(workspace("w1", "Demo")),
            workspaces: vec![workspace("w1", "Demo"), workspace("w2", "Segundo")],
            recent_workspace_ids: Vec::new(),
            has_server: true,
            handlers: all_handlers(),
            shortcuts: ShortcutOverrides::new(),
        }
    }

    fn find<'a>(commands: &'a [PaletteCommand], id: &str) -> &'a PaletteCommand {
        commands
            .iter()
            .find(|item| item.id == id)
            .unwrap_or_else(|| panic!("No existe la acción {id}"))
    }

    #[test]
    fn sin_workspace_solo_deja_crear_y_navegar() {
        let commands = build_palette_commands(&PaletteContext {
            workspace: None,
            has_server: false,
            handlers: BTreeMap::new(),
            ..context()
        });

        assert!(find(&commands, "workspace.create").enabled);
        assert!(find(&commands, "workspace.next").enabled);
        let settings = find(&commands, "workspace.settings");
        assert!(!settings.enabled);
        assert!(
            settings
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("Selecciona un workspace"))
        );
        assert!(!find(&commands, "session.new").enabled);
    }

    #[test]
    fn con_workspace_parado_las_acciones_de_servidor_piden_arrancarlo() {
        let commands = build_palette_commands(&PaletteContext {
            has_server: false,
            handlers: BTreeMap::new(),
            ..context()
        });
        let terminal = find(&commands, "panel.terminal");
        assert!(!terminal.enabled);
        assert!(
            terminal
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("Arranca el workspace"))
        );
    }

    #[test]
    fn acerca_de_esta_siempre_disponible_y_se_busca_por_acerca() {
        let commands = build_palette_commands(&PaletteContext {
            workspace: None,
            handlers: all_handlers(),
            ..context()
        });
        let about = find(&commands, "app.about");
        assert!(about.enabled);
        assert_eq!(filter_palette_commands(&commands, "acerca")[0].id, "app.about");
        assert_eq!(
            find(&build_palette_commands(&context()), "app.about").label,
            "Acerca de OpenTemplates"
        );
    }

    #[test]
    fn parar_y_eliminar_el_workspace_estan_en_el_catalogo() {
        let commands = build_palette_commands(&context());

        assert!(find(&commands, "workspace.stop").enabled);
        assert!(find(&commands, "workspace.delete").enabled);
        assert_eq!(find(&commands, "workspace.delete").group, PaletteGroup::Workspace);
    }

    #[test]
    fn los_handlers_deciden_disponibilidad_y_motivo() {
        let mut ctx = context();
        ctx.handlers.insert(
            "session.stop".into(),
            HandlerState {
                enabled: false,
                reason: Some("No hay ningún turno en curso.".into()),
            },
        );
        let commands = build_palette_commands(&ctx);
        let stop = find(&commands, "session.stop");
        assert!(!stop.enabled);
        assert_eq!(stop.reason.as_deref(), Some("No hay ningún turno en curso."));
    }

    #[test]
    fn los_workspaces_recientes_van_primero_y_el_activo_no_se_repite() {
        let commands = build_palette_commands(&PaletteContext {
            workspaces: vec![
                workspace("w1", "Demo"),
                workspace("w2", "Segundo"),
                workspace("w3", "Tercero"),
            ],
            recent_workspace_ids: vec!["w3".into(), "w1".into()],
            ..context()
        });
        let workspace_commands: Vec<&str> = commands
            .iter()
            .filter(|command| command.id.starts_with("workspace.select:"))
            .map(|command| command.id.as_str())
            .collect();
        assert_eq!(
            workspace_commands,
            vec![
                "workspace.select:w3",
                "workspace.select:w1",
                "workspace.select:w2"
            ]
        );
        let active = find(&commands, "workspace.select:w1");
        assert!(!active.enabled);
        assert!(active.label.contains("actual"));
    }

    #[test]
    fn cada_accion_declara_grupo_palabras_clave_y_atajos_cuando_toca() {
        let commands = build_palette_commands(&context());
        assert_eq!(
            find(&commands, "panel.terminal").shortcut,
            Some(Shortcut {
                key: "`".into(),
                mod_key: true,
                ..Shortcut::default()
            })
        );
        assert_eq!(
            find(&commands, "panel.preview").shortcut,
            Some(Shortcut {
                key: "v".into(),
                mod_key: true,
                shift: true,
                ..Shortcut::default()
            })
        );
        assert_eq!(
            find(&commands, "session.new").shortcut,
            Some(Shortcut {
                key: "n".into(),
                mod_key: true,
                ..Shortcut::default()
            })
        );
        assert_eq!(find(&commands, "session.goal").group, PaletteGroup::Sesion);
        assert!(
            find(&commands, "race.launch")
                .keywords
                .contains(&"comparar".to_string())
        );
    }

    #[test]
    fn usa_el_atajo_efectivo_y_oculta_las_acciones_sin_atajo() {
        let mut shortcuts = ShortcutOverrides::new();
        shortcuts.insert(
            "session.new".into(),
            Some(Shortcut {
                key: "j".into(),
                mod_key: true,
                ..Shortcut::default()
            }),
        );
        shortcuts.insert("panel.diff".into(), None);
        let commands = build_palette_commands(&PaletteContext {
            shortcuts,
            ..context()
        });

        assert_eq!(
            find(&commands, "session.new").shortcut,
            Some(Shortcut {
                key: "j".into(),
                mod_key: true,
                ..Shortcut::default()
            })
        );
        assert_eq!(find(&commands, "panel.diff").shortcut, None);
        assert_eq!(
            find(&commands, "panel.terminal").shortcut,
            Some(Shortcut {
                key: "`".into(),
                mod_key: true,
                ..Shortcut::default()
            })
        );
    }

    #[test]
    fn busca_por_prefijo_y_por_palabra() {
        let commands = build_palette_commands(&context());
        let prefix = filter_palette_commands(&commands, "term");
        assert_eq!(prefix[0].id, "panel.terminal");

        let word = filter_palette_commands(&commands, "objetivo");
        assert_eq!(word[0].id, "session.goal");
    }

    #[test]
    fn ignora_mayusculas_y_acentos() {
        let commands = build_palette_commands(&context());
        assert_eq!(
            filter_palette_commands(&commands, "SESIÓN")[0].id,
            "session.new"
        );
        assert_eq!(
            filter_palette_commands(&commands, "carrera")[0].id,
            "race.launch"
        );
    }

    #[test]
    fn varias_palabras_deben_coincidir_todas() {
        let commands = build_palette_commands(&context());
        assert_eq!(
            filter_palette_commands(&commands, "parar turno")[0].id,
            "session.stop"
        );
        assert!(filter_palette_commands(&commands, "parar terminal").is_empty());
    }

    #[test]
    fn premia_la_coincidencia_al_inicio_de_la_etiqueta() {
        let commands = build_palette_commands(&context());
        let results = filter_palette_commands(&commands, "nueva");
        assert_eq!(results[0].id, "session.new");
    }

    #[test]
    fn incluye_acciones_para_todas_las_vistas_existentes() {
        let commands = build_palette_commands(&context());
        for id in [
            "panel.workspace",
            "panel.files",
            "panel.terminal",
            "panel.chat",
            "panel.diff",
            "panel.features",
            "panel.delegations",
            "panel.race",
            "panel.preview",
        ] {
            assert!(find(&commands, id).enabled, "{id}");
        }
        assert_eq!(filter_palette_commands(&commands, "archivos")[0].id, "panel.files");
        assert_eq!(filter_palette_commands(&commands, "features")[0].id, "panel.features");
    }

    #[test]
    fn mantiene_las_acciones_deshabilitadas_para_explicar_el_motivo() {
        let without_workspace = build_palette_commands(&PaletteContext {
            workspace: None,
            handlers: BTreeMap::new(),
            ..context()
        });
        let results = filter_palette_commands(&without_workspace, "terminal");
        assert!(!results[0].enabled);
        assert!(results[0].reason.is_some());
    }

    #[test]
    fn sin_consulta_conserva_el_orden_del_catalogo() {
        let commands = build_palette_commands(&context());
        assert_eq!(filter_palette_commands(&commands, "  "), commands);
    }

    fn sample_commands() -> Vec<PaletteCommand> {
        vec![
            PaletteCommand {
                id: "a".into(),
                label: "A".into(),
                description: None,
                group: PaletteGroup::Workspace,
                keywords: Vec::new(),
                shortcut: None,
                enabled: true,
                reason: None,
            },
            PaletteCommand {
                id: "b".into(),
                label: "B".into(),
                description: None,
                group: PaletteGroup::Workspace,
                keywords: Vec::new(),
                shortcut: None,
                enabled: false,
                reason: None,
            },
            PaletteCommand {
                id: "c".into(),
                label: "C".into(),
                description: None,
                group: PaletteGroup::Workspace,
                keywords: Vec::new(),
                shortcut: None,
                enabled: true,
                reason: None,
            },
        ]
    }

    #[test]
    fn primero_y_ultimo_habilitados() {
        let commands = sample_commands();
        assert_eq!(first_enabled_index(&commands, 0), 0);
        assert_eq!(last_enabled_index(&commands), 2);
    }

    #[test]
    fn salta_deshabilitadas_y_da_la_vuelta() {
        let commands = sample_commands();
        assert_eq!(move_palette_selection(&commands, 0, 1), 2);
        assert_eq!(move_palette_selection(&commands, 2, 1), 0);
        assert_eq!(move_palette_selection(&commands, 0, -1), 2);
    }

    #[test]
    fn sin_opciones_habilitadas_no_hay_seleccion() {
        let disabled: Vec<PaletteCommand> = sample_commands()
            .into_iter()
            .map(|mut command| {
                command.enabled = false;
                command
            })
            .collect();
        assert_eq!(first_enabled_index(&disabled, 0), -1);
        assert_eq!(last_enabled_index(&disabled), -1);
        assert_eq!(move_palette_selection(&disabled, 0, 1), -1);
    }

    #[test]
    fn casos_limite_de_navegacion() {
        let empty: Vec<PaletteCommand> = Vec::new();
        assert_eq!(first_enabled_index(&empty, 0), -1);
        assert_eq!(last_enabled_index(&empty), -1);
        assert_eq!(move_palette_selection(&empty, 0, 1), -1);

        let commands = sample_commands();
        assert_eq!(first_enabled_index(&commands, 1), 2);
        assert_eq!(first_enabled_index(&commands, 3), 0);
        assert_eq!(first_enabled_index(&commands, -1), 2);
        assert_eq!(move_palette_selection(&commands, -1, 1), 2);
        assert_eq!(move_palette_selection(&commands, -1, -1), 2);
        assert_eq!(move_palette_selection(&commands, 5, 1), 0);
    }
}
