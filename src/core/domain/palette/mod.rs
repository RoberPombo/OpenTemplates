//! Paleta de comandos y atajos, portada de `OpenConfApp/src/domain/palette`.

pub mod actions;
pub mod catalog;
pub mod keybindings;

pub use actions::{
    PaletteAction, PaletteActionState, PaletteActionWorkspace, resolve_palette_action,
};
pub use catalog::{
    HandlerState, PALETTE_CATALOG, PaletteCatalogEntry, PaletteCommand, PaletteContext,
    PaletteGroup, PaletteWorkspace, build_palette_commands, filter_palette_commands,
    first_enabled_index, last_enabled_index, move_palette_selection,
};
pub use keybindings::{
    KEYBINDINGS, Keybinding, Shortcut, ShortcutContext, ShortcutEvent, ShortcutOverrides,
    capture_shortcut, effective_keybindings, effective_shortcut, format_shortcut,
    parse_shortcut_overrides, reserved_shortcut_reason, resolve_shortcut, resolve_shortcut_in,
    serialize_shortcut_overrides, shortcut_conflict, shortcut_for, shortcut_matches,
    shortcuts_equal, validate_shortcut,
};
