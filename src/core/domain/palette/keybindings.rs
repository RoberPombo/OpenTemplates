//! Atajos de teclado de la app: definición declarativa y resolución pura,
//! portados de `OpenConfApp/src/domain/palette/keybindings.ts`.
//!
//! `mod` (aquí `mod_key`) significa Ctrl en Linux/Windows y Cmd en macOS. Las
//! teclas sin modificador (Escape) nunca se resuelven mientras se escribe,
//! salvo el propio Escape, para no romper el composer ni Enter/Shift+Enter.
//!
//! Los overrides del usuario se guardan por id de acción. Un `None` significa
//! que esa acción se quedó sin atajo (por ejemplo al sustituir un conflicto).

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Combinación de teclas. Los flags omitidos equivalen a `false`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    pub key: String,
    #[serde(default, rename = "mod", skip_serializing_if = "is_false")]
    pub mod_key: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub shift: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub alt: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Shortcut {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            ..Self::default()
        }
    }
}

/// Atajo declarativo del catálogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keybinding {
    pub id: String,
    pub label: String,
    /// Sin atajo por defecto: se puede asignar desde Ajustes → Atajos.
    pub shortcut: Option<Shortcut>,
}

/// Combinaciones personalizadas por el usuario, indexadas por id de acción.
pub type ShortcutOverrides = BTreeMap<String, Option<Shortcut>>;

/// Pulsación de teclado que se intenta resolver como atajo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShortcutEvent {
    pub key: String,
    /// Código físico (KeyboardEvent.code); desambigua según la distribución.
    pub code: Option<String>,
    pub ctrl_key: bool,
    pub meta_key: bool,
    pub shift_key: bool,
    pub alt_key: bool,
    pub default_prevented: bool,
}

/// Contexto de foco en el que se pulsa el atajo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShortcutContext {
    /// La paleta abierta gestiona sus propias teclas.
    pub palette_open: bool,
    /// El foco está en el textarea del composer.
    pub in_composer: bool,
    /// El foco está en cualquier campo editable.
    pub in_editable: bool,
}

fn binding(id: &str, label: &str, shortcut: Option<Shortcut>) -> Keybinding {
    Keybinding {
        id: id.to_string(),
        label: label.to_string(),
        shortcut,
    }
}

/// Set mínimo y coherente con la UI; el orden es el de la página de atajos.
pub static KEYBINDINGS: LazyLock<Vec<Keybinding>> = LazyLock::new(|| {
    vec![
        binding(
            "palette.open",
            "Abrir la paleta de comandos",
            Some(Shortcut {
                key: "k".into(),
                mod_key: true,
                ..Shortcut::default()
            }),
        ),
        binding(
            "session.new",
            "Nueva sesión en el workspace",
            Some(Shortcut {
                key: "n".into(),
                mod_key: true,
                ..Shortcut::default()
            }),
        ),
        binding(
            "session.stop",
            "Parar el turno en curso",
            Some(Shortcut {
                key: ".".into(),
                mod_key: true,
                ..Shortcut::default()
            }),
        ),
        binding(
            "panel.close",
            "Cerrar el panel o dock activo",
            Some(Shortcut::new("Escape")),
        ),
        binding(
            "workspace.next",
            "Ir al workspace siguiente",
            Some(Shortcut {
                key: "ArrowRight".into(),
                mod_key: true,
                alt: true,
                ..Shortcut::default()
            }),
        ),
        binding(
            "workspace.previous",
            "Ir al workspace anterior",
            Some(Shortcut {
                key: "ArrowLeft".into(),
                mod_key: true,
                alt: true,
                ..Shortcut::default()
            }),
        ),
        binding("workspace.stop", "Parar el workspace activo", None),
        binding("workspace.delete", "Eliminar el workspace activo", None),
        binding(
            "panel.terminal",
            "Abrir o cerrar el terminal",
            Some(Shortcut {
                key: "`".into(),
                mod_key: true,
                ..Shortcut::default()
            }),
        ),
        binding(
            "panel.diff",
            "Abrir el panel de diff y cambios",
            Some(Shortcut {
                key: "d".into(),
                mod_key: true,
                shift: true,
                ..Shortcut::default()
            }),
        ),
        binding(
            "panel.preview",
            "Abrir o cerrar la vista previa de la app",
            Some(Shortcut {
                key: "v".into(),
                mod_key: true,
                shift: true,
                ..Shortcut::default()
            }),
        ),
    ]
});

fn is_known_id(id: &str) -> bool {
    KEYBINDINGS.iter().any(|binding| binding.id == id)
}

/// Teclas que por sí solas no forman una combinación.
const MODIFIER_KEYS: &[&str] = &[
    "Control",
    "Shift",
    "Alt",
    "Meta",
    "AltGraph",
    "CapsLock",
    "NumLock",
    "ScrollLock",
    "Dead",
    "Unidentified",
    "Process",
    "Fn",
];

fn is_modifier_key(key: &str) -> bool {
    MODIFIER_KEYS.contains(&key)
}

fn shortcut(key: &str, mod_key: bool, shift: bool, alt: bool) -> Shortcut {
    Shortcut {
        key: key.to_string(),
        mod_key,
        shift,
        alt,
    }
}

/// Atajos que gestiona el sistema o la ventana antes de llegar a la página.
static RESERVED_SHORTCUTS: LazyLock<Vec<(Shortcut, &'static str)>> = LazyLock::new(|| {
    vec![
        (shortcut("q", true, false, false), "cierra la aplicación"),
        (shortcut("w", true, false, false), "cierra la ventana"),
        (shortcut("r", true, false, false), "recarga la ventana"),
        (
            shortcut("c", true, false, false),
            "copia en los campos de texto",
        ),
        (shortcut("v", true, false, false), "pega en los campos de texto"),
        (
            shortcut("x", true, false, false),
            "corta en los campos de texto",
        ),
        (
            shortcut("a", true, false, false),
            "selecciona todo en los campos de texto",
        ),
        (
            shortcut("z", true, false, false),
            "deshace en los campos de texto",
        ),
        (shortcut("F5", false, false, false), "recarga la ventana"),
        (
            shortcut("F11", false, false, false),
            "pone la ventana en pantalla completa",
        ),
        (
            shortcut("F12", false, false, false),
            "abre las herramientas de desarrollo",
        ),
        (
            shortcut("i", true, true, false),
            "abre las herramientas de desarrollo",
        ),
        (shortcut("F4", false, false, true), "cierra la ventana"),
    ]
});

pub fn shortcut_for(id: &str) -> Option<Shortcut> {
    KEYBINDINGS
        .iter()
        .find(|binding| binding.id == id)
        .and_then(|binding| binding.shortcut.clone())
}

pub fn normalize_key(key: &str) -> String {
    if key == " " {
        return "Space".into();
    }
    if key.chars().count() == 1 {
        return key.to_lowercase();
    }
    if key == "Esc" {
        return "Escape".into();
    }
    key.to_string()
}

pub fn shortcuts_equal(a: &Shortcut, b: &Shortcut) -> bool {
    normalize_key(&a.key) == normalize_key(&b.key)
        && a.mod_key == b.mod_key
        && a.shift == b.shift
        && a.alt == b.alt
}

/// Convierte la pulsación en un atajo, o `None` si solo se pulsaron
/// modificadores. No valida el resultado: `validate_shortcut` decide si sirve.
pub fn capture_shortcut(event: &ShortcutEvent) -> Option<Shortcut> {
    let key = normalize_key(&event.key);
    if key.is_empty() || is_modifier_key(&key) {
        return None;
    }
    Some(Shortcut {
        key,
        mod_key: event.ctrl_key || event.meta_key,
        shift: event.shift_key,
        alt: event.alt_key,
    })
}

/// Motivo por el que un atajo no sirve, o `None` si es válido.
/// Las teclas sueltas romperían la escritura; Escape es la única excepción.
pub fn validate_shortcut(shortcut: &Shortcut) -> Option<String> {
    let key = normalize_key(&shortcut.key);
    if is_modifier_key(&key) {
        return Some("Pulsa una tecla además de los modificadores.".into());
    }
    if !shortcut.mod_key && !shortcut.alt && key != "Escape" {
        return Some(
            "Necesita Ctrl/Cmd o Alt: una tecla suelta rompería la escritura.".into(),
        );
    }
    None
}

/// Motivo si el atajo lo gestiona el sistema antes de llegar a la app.
pub fn reserved_shortcut_reason(shortcut: &Shortcut) -> Option<String> {
    RESERVED_SHORTCUTS
        .iter()
        .find(|(reserved, _)| shortcuts_equal(reserved, shortcut))
        .map(|(_, reason)| (*reason).to_string())
}

/// Catálogo con los overrides aplicados y sin las acciones que quedaron sin atajo.
pub fn effective_keybindings(overrides: &ShortcutOverrides) -> Vec<Keybinding> {
    let mut bindings = Vec::new();
    for binding in KEYBINDINGS.iter() {
        let override_value = overrides.get(&binding.id);
        if matches!(override_value, Some(None)) {
            continue;
        }
        let shortcut = match override_value {
            Some(Some(override_shortcut)) => Some(override_shortcut.clone()),
            _ => binding.shortcut.clone(),
        };
        let Some(shortcut) = shortcut else {
            continue;
        };
        bindings.push(Keybinding {
            id: binding.id.clone(),
            label: binding.label.clone(),
            shortcut: Some(shortcut),
        });
    }
    bindings
}

/// Atajo efectivo de una acción, o `None` si se quedó sin atajo.
pub fn effective_shortcut(id: &str, overrides: &ShortcutOverrides) -> Option<Shortcut> {
    match overrides.get(id) {
        Some(None) => None,
        Some(Some(override_shortcut)) => Some(override_shortcut.clone()),
        None => shortcut_for(id),
    }
}

/// Acción que ya usa esa combinación, ignorando la que se está editando.
pub fn shortcut_conflict(
    shortcut: &Shortcut,
    id: &str,
    overrides: &ShortcutOverrides,
) -> Option<Keybinding> {
    effective_keybindings(overrides).into_iter().find(|binding| {
        binding.id != id
            && binding
                .shortcut
                .as_ref()
                .is_some_and(|existing| shortcuts_equal(existing, shortcut))
    })
}

/// ¿La tecla de este evento activa este atajo en este contexto?
/// Los atajos con modificador funcionan con el foco en el composer; las teclas
/// sueltas solo fuera de campos editables (Escape es la excepción).
pub fn shortcut_matches(
    event: &ShortcutEvent,
    shortcut: &Shortcut,
    context: &ShortcutContext,
) -> bool {
    if event.default_prevented || context.palette_open {
        return false;
    }
    let mod_key = event.ctrl_key || event.meta_key;
    if shortcut.mod_key != mod_key {
        return false;
    }
    if shortcut.shift != event.shift_key {
        return false;
    }
    if shortcut.alt != event.alt_key {
        return false;
    }
    // La tecla de la tilde inversa cambia de carácter según la distribución (en
    // español produce `º`). El atajo se define por la tecla física `Backquote`.
    let key_matches = normalize_key(&event.key) == normalize_key(&shortcut.key)
        || (shortcut.key == "`" && event.code.as_deref() == Some("Backquote"));
    if !key_matches {
        return false;
    }

    let has_modifier = mod_key || event.alt_key || event.shift_key;
    if !has_modifier && normalize_key(&event.key) != "Escape" {
        if context.in_composer || context.in_editable {
            return false;
        }
    }
    true
}

/// Primer atajo que casa con el evento, o `None`.
pub fn resolve_shortcut(event: &ShortcutEvent, context: &ShortcutContext) -> Option<String> {
    resolve_shortcut_in(event, context, &KEYBINDINGS)
}

/// Variante de `resolve_shortcut` que usa una lista de atajos concreta
/// (por ejemplo, los efectivos con overrides).
pub fn resolve_shortcut_in(
    event: &ShortcutEvent,
    context: &ShortcutContext,
    bindings: &[Keybinding],
) -> Option<String> {
    for binding in bindings {
        if let Some(shortcut) = &binding.shortcut {
            if shortcut_matches(event, shortcut, context) {
                return Some(binding.id.clone());
            }
        }
    }
    None
}

fn is_mac(platform: &str) -> bool {
    let lower = platform.to_lowercase();
    ["mac", "iphone", "ipad", "darwin"]
        .iter()
        .any(|needle| lower.contains(needle))
}

fn key_label(key: &str) -> String {
    let label = match key {
        "ArrowRight" => "→",
        "ArrowLeft" => "←",
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "Escape" => "Esc",
        "Space" => "Espacio",
        "Enter" => "Enter",
        "Tab" => "Tab",
        "Backspace" => "Retroceso",
        "Delete" => "Supr",
        "Home" => "Inicio",
        "End" => "Fin",
        "PageUp" => "RePág",
        "PageDown" => "AvPág",
        _ => {
            if key.chars().count() == 1 {
                return key.to_uppercase();
            }
            return key.to_string();
        }
    };
    label.to_string()
}

/// Etiqueta legible, p. ej. `Cmd+K` en macOS y `Ctrl+K` en el resto.
pub fn format_shortcut(shortcut: &Shortcut, platform: &str) -> String {
    let mac = is_mac(platform);
    let mut parts: Vec<String> = Vec::new();
    if shortcut.mod_key {
        parts.push(if mac { "⌘" } else { "Ctrl" }.to_string());
    }
    if shortcut.alt {
        parts.push(if mac { "⌥" } else { "Alt" }.to_string());
    }
    if shortcut.shift {
        parts.push(if mac { "⇧" } else { "Shift" }.to_string());
    }
    let key = normalize_key(&shortcut.key);
    parts.push(key_label(&key));
    if mac {
        parts.join("")
    } else {
        parts.join("+")
    }
}

fn parse_shortcut_value(value: &Value) -> Option<Shortcut> {
    let record = value.as_object()?;
    let key = record.get("key")?.as_str()?;
    if key.is_empty() {
        return None;
    }
    for flag in ["mod", "shift", "alt"] {
        if let Some(flag_value) = record.get(flag) {
            if !flag_value.is_boolean() {
                return None;
            }
        }
    }
    let shortcut = Shortcut {
        key: normalize_key(key),
        mod_key: record.get("mod") == Some(&Value::Bool(true)),
        shift: record.get("shift") == Some(&Value::Bool(true)),
        alt: record.get("alt") == Some(&Value::Bool(true)),
    };
    if validate_shortcut(&shortcut).is_some() {
        return None;
    }
    Some(shortcut)
}

fn parse_shortcut_from_struct(shortcut: &Shortcut) -> Option<Shortcut> {
    if shortcut.key.is_empty() {
        return None;
    }
    let shortcut = Shortcut {
        key: normalize_key(&shortcut.key),
        mod_key: shortcut.mod_key,
        shift: shortcut.shift,
        alt: shortcut.alt,
    };
    if validate_shortcut(&shortcut).is_some() {
        return None;
    }
    Some(shortcut)
}

/// Lee la preferencia guardada. Cualquier dato corrupto, id desconocido o
/// combinación prohibida se descarta para volver a los valores por defecto.
pub fn parse_shortcut_overrides(raw: Option<&str>) -> ShortcutOverrides {
    let Some(raw) = raw.filter(|raw| !raw.is_empty()) else {
        return ShortcutOverrides::new();
    };
    let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
        return ShortcutOverrides::new();
    };
    let Some(entries) = parsed.as_object() else {
        return ShortcutOverrides::new();
    };
    let mut overrides = ShortcutOverrides::new();
    for (id, value) in entries {
        if !is_known_id(id) {
            continue;
        }
        if value.is_null() {
            overrides.insert(id.clone(), None);
            continue;
        }
        if let Some(shortcut) = parse_shortcut_value(value) {
            overrides.insert(id.clone(), Some(shortcut));
        }
    }
    overrides
}

/// Serializa solo las acciones conocidas y válidas, en el orden del catálogo.
pub fn serialize_shortcut_overrides(overrides: &ShortcutOverrides) -> String {
    let mut parts: Vec<String> = Vec::new();
    for binding in KEYBINDINGS.iter() {
        let Some(value) = overrides.get(&binding.id) else {
            continue;
        };
        let serialized_value = match value {
            None => "null".to_string(),
            Some(shortcut) => {
                let Some(shortcut) = parse_shortcut_from_struct(shortcut) else {
                    continue;
                };
                serde_json::to_string(&shortcut).expect("shortcut serializable")
            }
        };
        let key = serde_json::to_string(&binding.id).expect("id serializable");
        parts.push(format!("{key}:{serialized_value}"));
    }
    format!("{{{}}}", parts.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn event(key: &str) -> ShortcutEvent {
        ShortcutEvent {
            key: key.to_string(),
            ..ShortcutEvent::default()
        }
    }

    fn ctrl_event(key: &str) -> ShortcutEvent {
        ShortcutEvent {
            ctrl_key: true,
            ..event(key)
        }
    }

    fn overrides(pairs: Vec<(&str, Option<Shortcut>)>) -> ShortcutOverrides {
        pairs
            .into_iter()
            .map(|(id, value)| (id.to_string(), value))
            .collect()
    }

    #[test]
    fn la_paleta_responde_a_ctrl_k_y_cmd_k() {
        let empty = ShortcutContext::default();
        assert_eq!(
            resolve_shortcut(&ctrl_event("k"), &empty),
            Some("palette.open".into())
        );
        let meta = ShortcutEvent {
            meta_key: true,
            ..event("k")
        };
        assert_eq!(resolve_shortcut(&meta, &empty), Some("palette.open".into()));
    }

    #[test]
    fn las_teclas_sueltas_no_disparan_atajos() {
        let empty = ShortcutContext::default();
        assert_eq!(resolve_shortcut(&event("k"), &empty), None);
        let shifted = ShortcutEvent {
            shift_key: true,
            ..event("d")
        };
        assert_eq!(resolve_shortcut(&shifted, &empty), None);
    }

    #[test]
    fn funciona_con_el_foco_en_el_composer_sin_tocar_enter() {
        let context = ShortcutContext {
            in_composer: true,
            in_editable: true,
            ..ShortcutContext::default()
        };
        assert_eq!(
            resolve_shortcut(&ctrl_event("k"), &context),
            Some("palette.open".into())
        );
        assert_eq!(resolve_shortcut(&event("Enter"), &context), None);
        let shift_enter = ShortcutEvent {
            shift_key: true,
            ..event("Enter")
        };
        assert_eq!(resolve_shortcut(&shift_enter, &context), None);
        assert_eq!(resolve_shortcut(&event("ArrowLeft"), &context), None);
    }

    #[test]
    fn escape_cierra_el_dock_activo_aunque_se_este_escribiendo() {
        let context = ShortcutContext {
            in_composer: true,
            in_editable: true,
            ..ShortcutContext::default()
        };
        assert_eq!(
            resolve_shortcut(&event("Escape"), &context),
            Some("panel.close".into())
        );
        assert_eq!(
            resolve_shortcut(&event("Escape"), &ShortcutContext::default()),
            Some("panel.close".into())
        );
    }

    #[test]
    fn respeta_default_prevented_y_los_campos_editables() {
        let prevented = ShortcutEvent {
            default_prevented: true,
            ..ctrl_event("k")
        };
        assert_eq!(
            resolve_shortcut(&prevented, &ShortcutContext::default()),
            None
        );
        let palette = ShortcutContext {
            palette_open: true,
            ..ShortcutContext::default()
        };
        assert_eq!(resolve_shortcut(&event("Escape"), &palette), None);
    }

    #[test]
    fn cambia_de_workspace_y_abre_terminal_y_diff() {
        let empty = ShortcutContext::default();
        let next = ShortcutEvent {
            alt_key: true,
            ..ctrl_event("ArrowRight")
        };
        assert_eq!(
            resolve_shortcut(&next, &empty),
            Some("workspace.next".into())
        );
        let prev = ShortcutEvent {
            meta_key: true,
            alt_key: true,
            ..event("ArrowLeft")
        };
        assert_eq!(
            resolve_shortcut(&prev, &empty),
            Some("workspace.previous".into())
        );
        assert_eq!(
            resolve_shortcut(&ctrl_event("`"), &empty),
            Some("panel.terminal".into())
        );
        // Teclado español: la tecla física Backquote produce `º`; debe valer igual.
        let spanish = ShortcutEvent {
            code: Some("Backquote".into()),
            ..ctrl_event("º")
        };
        assert_eq!(
            resolve_shortcut(&spanish, &empty),
            Some("panel.terminal".into())
        );
        let spanish_no_mod = ShortcutEvent {
            code: Some("Backquote".into()),
            ..event("º")
        };
        assert_eq!(resolve_shortcut(&spanish_no_mod, &empty), None);
        let spanish_shift = ShortcutEvent {
            shift_key: true,
            ..spanish.clone()
        };
        assert_eq!(resolve_shortcut(&spanish_shift, &empty), None);

        let diff = ShortcutEvent {
            shift_key: true,
            ..ctrl_event("d")
        };
        assert_eq!(
            resolve_shortcut(&diff, &empty),
            Some("panel.diff".into())
        );
        let preview = ShortcutEvent {
            shift_key: true,
            ..ctrl_event("v")
        };
        assert_eq!(
            resolve_shortcut(&preview, &empty),
            Some("panel.preview".into())
        );
    }

    #[test]
    fn parar_el_turno_usa_ctrl_punto() {
        let empty = ShortcutContext::default();
        assert_eq!(
            resolve_shortcut(&ctrl_event("."), &empty),
            Some("session.stop".into())
        );
        let shifted = ShortcutEvent {
            shift_key: true,
            ..ctrl_event(".")
        };
        assert_eq!(resolve_shortcut(&shifted, &empty), None);
    }

    #[test]
    fn un_atajo_exige_exactamente_sus_modificadores() {
        let shortcut = shortcut_for("session.new").unwrap();
        let empty = ShortcutContext::default();
        assert!(shortcut_matches(&ctrl_event("n"), &shortcut, &empty));
        let shifted = ShortcutEvent {
            shift_key: true,
            ..ctrl_event("n")
        };
        assert!(!shortcut_matches(&shifted, &shortcut, &empty));
    }

    #[test]
    fn el_listado_no_repite_ids() {
        let ids: HashSet<&str> = KEYBINDINGS.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids.len(), KEYBINDINGS.len());
    }

    #[test]
    fn formatea_para_linux_y_macos() {
        let ctrl_k = Shortcut {
            key: "k".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert_eq!(format_shortcut(&ctrl_k, "Linux"), "Ctrl+K");
        assert_eq!(format_shortcut(&ctrl_k, "MacIntel"), "⌘K");
        let arrow = Shortcut {
            key: "ArrowRight".into(),
            mod_key: true,
            alt: true,
            ..Shortcut::default()
        };
        assert_eq!(format_shortcut(&arrow, "Linux"), "Ctrl+Alt+→");
        assert_eq!(
            format_shortcut(&Shortcut::new("Escape"), "Linux"),
            "Esc"
        );
    }

    #[test]
    fn etiqueta_teclas_especiales_y_normaliza_el_espacio() {
        let space = Shortcut {
            key: " ".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert_eq!(format_shortcut(&space, "Linux"), "Ctrl+Espacio");
        let named_space = Shortcut {
            key: "Space".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert_eq!(format_shortcut(&named_space, "Linux"), "Ctrl+Espacio");
        let enter = Shortcut {
            key: "Enter".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert_eq!(format_shortcut(&enter, "Linux"), "Ctrl+Enter");
    }

    #[test]
    fn aplica_combinaciones_y_desasigna_acciones() {
        let custom = overrides(vec![
            (
                "session.new",
                Some(Shortcut {
                    key: "j".into(),
                    mod_key: true,
                    ..Shortcut::default()
                }),
            ),
            ("panel.close", None),
        ]);
        let bindings = effective_keybindings(&custom);
        assert_eq!(
            bindings
                .iter()
                .find(|b| b.id == "session.new")
                .and_then(|b| b.shortcut.clone()),
            Some(Shortcut {
                key: "j".into(),
                mod_key: true,
                ..Shortcut::default()
            })
        );
        assert!(
            bindings
                .iter()
                .all(|b| b.id != "panel.close")
        );
        assert_eq!(
            effective_shortcut("palette.open", &custom),
            Some(Shortcut {
                key: "k".into(),
                mod_key: true,
                ..Shortcut::default()
            })
        );
        assert_eq!(effective_shortcut("panel.close", &custom), None);
        assert!(shortcuts_equal(
            &Shortcut {
                key: "J".into(),
                mod_key: true,
                ..Shortcut::default()
            },
            &Shortcut {
                key: "j".into(),
                mod_key: true,
                ..Shortcut::default()
            }
        ));
    }

    #[test]
    fn el_teclado_resuelve_la_combinacion_efectiva() {
        let custom = overrides(vec![
            (
                "session.new",
                Some(Shortcut {
                    key: "j".into(),
                    mod_key: true,
                    ..Shortcut::default()
                }),
            ),
            ("panel.close", None),
        ]);
        let bindings = effective_keybindings(&custom);
        let empty = ShortcutContext::default();
        assert_eq!(
            resolve_shortcut_in(&ctrl_event("j"), &empty, &bindings),
            Some("session.new".into())
        );
        assert_eq!(
            resolve_shortcut_in(&ctrl_event("n"), &empty, &bindings),
            None
        );
        assert_eq!(
            resolve_shortcut_in(&event("Escape"), &empty, &bindings),
            None
        );
    }

    #[test]
    fn ignora_ids_desconocidos_y_conserva_el_orden_del_catalogo() {
        let unknown = overrides(vec![(
            "no.existe",
            Some(Shortcut {
                key: "x".into(),
                mod_key: true,
                ..Shortcut::default()
            }),
        )]);
        let bindings = effective_keybindings(&unknown);
        let assigned: Vec<&str> = KEYBINDINGS
            .iter()
            .filter(|binding| binding.shortcut.is_some())
            .map(|binding| binding.id.as_str())
            .collect();
        let effective: Vec<&str> = bindings.iter().map(|binding| binding.id.as_str()).collect();
        assert_eq!(bindings.len(), assigned.len());
        assert_eq!(effective, assigned);
    }

    #[test]
    fn detecta_la_accion_que_ya_usa_la_combinacion() {
        let empty = ShortcutOverrides::new();
        let next = Shortcut {
            key: "n".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert_eq!(
            shortcut_conflict(&next, "palette.open", &empty).map(|b| b.id),
            Some("session.new".into())
        );
        let open = Shortcut {
            key: "k".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert!(shortcut_conflict(&open, "palette.open", &empty).is_none());
        let shifted = Shortcut {
            key: "k".into(),
            mod_key: true,
            shift: true,
            ..Shortcut::default()
        };
        assert!(shortcut_conflict(&shifted, "session.new", &empty).is_none());
    }

    #[test]
    fn respeta_las_acciones_que_se_quedaron_sin_atajo() {
        let custom = overrides(vec![("palette.open", None)]);
        let open = Shortcut {
            key: "k".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert!(shortcut_conflict(&open, "session.new", &custom).is_none());
    }

    #[test]
    fn los_modificadores_solos_no_forman_una_combinacion() {
        for event in [
            ShortcutEvent {
                ctrl_key: true,
                ..event("Control")
            },
            ShortcutEvent {
                shift_key: true,
                ..event("Shift")
            },
            ShortcutEvent {
                meta_key: true,
                ..event("Meta")
            },
        ] {
            assert_eq!(capture_shortcut(&event), None);
        }
    }

    #[test]
    fn normaliza_la_tecla_capturada() {
        let k = ShortcutEvent {
            ctrl_key: true,
            shift_key: true,
            ..event("K")
        };
        assert_eq!(
            capture_shortcut(&k),
            Some(Shortcut {
                key: "k".into(),
                mod_key: true,
                shift: true,
                alt: false
            })
        );
        let space = capture_shortcut(&event(" "));
        assert_eq!(space.map(|s| s.key), Some("Space".into()));
        let esc = capture_shortcut(&event("Esc"));
        assert_eq!(esc.map(|s| s.key), Some("Escape".into()));
    }

    #[test]
    fn rechaza_lo_que_romperia_la_escritura() {
        assert!(
            validate_shortcut(&Shortcut::new("j"))
                .unwrap()
                .contains("Ctrl")
        );
        assert!(validate_shortcut(&Shortcut {
            key: "J".into(),
            shift: true,
            ..Shortcut::default()
        })
        .is_some());
        assert!(validate_shortcut(&Shortcut {
            key: "Control".into(),
            mod_key: true,
            ..Shortcut::default()
        })
        .is_some());
        assert!(validate_shortcut(&Shortcut::new("Escape")).is_none());
        assert!(validate_shortcut(&Shortcut {
            key: "k".into(),
            mod_key: true,
            ..Shortcut::default()
        })
        .is_none());
        assert!(validate_shortcut(&Shortcut {
            key: "k".into(),
            alt: true,
            ..Shortcut::default()
        })
        .is_none());
    }

    #[test]
    fn avisa_de_los_atajos_que_gestiona_el_sistema() {
        let close = Shortcut {
            key: "w".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert!(
            reserved_shortcut_reason(&close)
                .unwrap()
                .contains("ventana")
        );
        let copy = Shortcut {
            key: "c".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert!(reserved_shortcut_reason(&copy).unwrap().contains("copia"));
        let open = Shortcut {
            key: "k".into(),
            mod_key: true,
            ..Shortcut::default()
        };
        assert!(reserved_shortcut_reason(&open).is_none());
        assert!(reserved_shortcut_reason(&Shortcut::new("Escape")).is_none());
    }

    #[test]
    fn serializa_y_parsea_sin_perder_informacion() {
        let original = overrides(vec![
            (
                "session.new",
                Some(Shortcut {
                    key: "j".into(),
                    mod_key: true,
                    ..Shortcut::default()
                }),
            ),
            ("panel.close", None),
            (
                "panel.preview",
                Some(Shortcut {
                    key: "p".into(),
                    mod_key: true,
                    shift: true,
                    ..Shortcut::default()
                }),
            ),
        ]);
        let raw = serialize_shortcut_overrides(&original);
        assert_eq!(parse_shortcut_overrides(Some(&raw)), original);
    }

    #[test]
    fn serializa_en_el_orden_del_catalogo_y_omite_lo_desconocido() {
        let custom = overrides(vec![
            (
                "panel.preview",
                Some(Shortcut {
                    key: "p".into(),
                    mod_key: true,
                    ..Shortcut::default()
                }),
            ),
            ("palette.open", None),
            (
                "no.existe",
                Some(Shortcut {
                    key: "x".into(),
                    mod_key: true,
                    ..Shortcut::default()
                }),
            ),
        ]);
        let raw = serialize_shortcut_overrides(&custom);
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        let keys: Vec<&str> = parsed
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(keys, vec!["palette.open", "panel.preview"]);
        // El orden del texto JSON también es el del catálogo.
        assert!(
            raw.find("palette.open").unwrap() < raw.find("panel.preview").unwrap(),
            "{raw}"
        );
    }

    #[test]
    fn degrada_a_los_valores_por_defecto_con_datos_corruptos() {
        let empty = ShortcutOverrides::new();
        assert_eq!(parse_shortcut_overrides(None), empty);
        assert_eq!(parse_shortcut_overrides(Some("")), empty);
        assert_eq!(parse_shortcut_overrides(Some("{")), empty);
        assert_eq!(parse_shortcut_overrides(Some("[]")), empty);
        assert_eq!(
            parse_shortcut_overrides(Some(r#"{"no.existe":{"key":"x","mod":true}}"#)),
            empty
        );
        assert_eq!(
            parse_shortcut_overrides(Some(r#"{"session.new":{"key":"j"}}"#)),
            empty
        );
        assert_eq!(
            parse_shortcut_overrides(Some(r#"{"session.new":{"key":"j","mod":"si"}}"#)),
            empty
        );
        assert_eq!(
            parse_shortcut_overrides(Some(
                r#"{"session.new":{"key":"Control","mod":true}}"#
            )),
            empty
        );
    }

    #[test]
    fn conserva_las_acciones_sin_atajo() {
        let parsed = parse_shortcut_overrides(Some(r#"{"panel.close":null}"#));
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed.get("panel.close"), Some(&None));
    }
}
