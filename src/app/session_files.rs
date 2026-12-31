//! Import/export de ficheros de sesión desde la UI.
//!
//! Los botones de importar/exportar abren el diálogo nativo con `rfd`
//! (`pick_file` con filtro `.json` y `save_file` con `.json`/`.md` según el
//! formato). Si el diálogo no está disponible o falla, se usa como fallback la
//! ruta absoluta escrita a mano en el campo de la UI. Igual que el flujo Tauri,
//! cada operación empieza pidiendo un ticket de un solo uso a
//! `begin_session_file` y luego llama a `read_text_file` o `write_text_file`
//! con ese ticket.
//!
//! Si el fichero ya existe, la primera escritura devuelve `Exists` sin tocar
//! nada; la UI pide confirmación y reintenta con `overwrite = true`, lo que
//! vuelve a pasar por `begin_session_file` y emite un ticket nuevo.

use crate::core::commands::session_files::{begin_session_file, read_text_file, write_text_file};
use crate::core::state::AppState;
use rfd::FileDialog;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionDialogOutcome {
    Picked(String),
    Cancelled,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionPathChoice {
    Use(String),
    Cancelled,
    NeedsManualPath,
}

/// Decide la ruta final: la elegida en el diálogo manda; si el diálogo no está
/// disponible o falla, se usa la ruta manual como fallback. Cancelar no toca
/// el campo manual.
pub fn resolve_path_choice(
    outcome: SessionDialogOutcome,
    fallback: &str,
) -> SessionPathChoice {
    let fallback = fallback.trim();
    let use_fallback = || {
        if fallback.is_empty() {
            SessionPathChoice::NeedsManualPath
        } else {
            SessionPathChoice::Use(fallback.to_string())
        }
    };
    match outcome {
        SessionDialogOutcome::Picked(path) => {
            if path.trim().is_empty() {
                use_fallback()
            } else {
                SessionPathChoice::Use(path)
            }
        }
        SessionDialogOutcome::Cancelled => SessionPathChoice::Cancelled,
        SessionDialogOutcome::Unavailable => use_fallback(),
    }
}

/// Filtro del diálogo de importación: solo `.json`.
pub fn import_filter() -> (&'static str, &'static [&'static str]) {
    ("Sesión JSON", &["json"])
}

/// Filtro, nombre por defecto y extensión del diálogo de exportación.
pub fn export_filter(format: &str) -> (&'static str, &'static str, &'static [&'static str]) {
    if format == "markdown" {
        ("Sesión Markdown", "sesion.md", &["md"])
    } else {
        ("Sesión JSON", "sesion.json", &["json"])
    }
}

/// En Linux el backend `xdg-portal` necesita sesión D-Bus y, si falla, `rfd`
/// recurre a `zenity`. Sin ninguno de los dos el diálogo no puede abrirse.
pub fn dialog_available() -> bool {
    if cfg!(target_os = "linux") {
        let has_dbus = std::env::var_os("DBUS_SESSION_BUS_ADDRESS")
            .is_some_and(|value| !value.is_empty());
        has_dbus || which::which("zenity").is_ok()
    } else {
        true
    }
}

fn run_dialog(dialog: impl FnOnce() -> Option<PathBuf> + std::panic::UnwindSafe) -> SessionDialogOutcome {
    if !dialog_available() {
        return SessionDialogOutcome::Unavailable;
    }
    match std::panic::catch_unwind(dialog) {
        Ok(Some(path)) => SessionDialogOutcome::Picked(path.to_string_lossy().into_owned()),
        Ok(None) => SessionDialogOutcome::Cancelled,
        Err(_) => SessionDialogOutcome::Unavailable,
    }
}

/// Abre el diálogo nativo de lectura con filtro `.json`.
pub fn pick_import_dialog() -> SessionDialogOutcome {
    let (name, extensions) = import_filter();
    run_dialog(move || {
        FileDialog::new()
            .set_title("Importar sesión")
            .add_filter(name, extensions)
            .pick_file()
    })
}

/// Abre el diálogo nativo de guardado con filtro `.json` o `.md` según el
/// formato seleccionado.
pub fn pick_export_dialog(format: &str) -> SessionDialogOutcome {
    let (_, default_name, _) = export_filter(format);
    pick_export_dialog_named(format, default_name)
}

/// Igual que `pick_export_dialog`, pero con un nombre de archivo sugerido
/// (p. ej. el título de la sesión exportada).
pub fn pick_export_dialog_named(format: &str, default_name: &str) -> SessionDialogOutcome {
    let format = format.to_string();
    let default_name = default_name.to_string();
    run_dialog(move || {
        let (name, fallback_name, extensions) = export_filter(&format);
        let file_name = if default_name.trim().is_empty() {
            fallback_name
        } else {
            default_name.as_str()
        };
        FileDialog::new()
            .set_title("Exportar sesión")
            .add_filter(name, extensions)
            .set_file_name(file_name)
            .save_file()
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedSession {
    pub path: String,
    pub contents: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportOutcome {
    Saved(String),
    Exists(String),
}

/// Lee un fichero de sesión `.json` con un ticket de un solo uso.
pub fn read_session_path(state: &AppState, raw_path: &str) -> Result<ImportedSession, String> {
    let ticket = begin_session_file(state, raw_path, "read", None)?;
    let contents = read_text_file(state, ticket.path.clone(), ticket.token)?;
    Ok(ImportedSession {
        path: ticket.path,
        contents,
    })
}

/// Escribe un fichero de sesión `.json` o `.md` con un ticket de un solo uso.
/// Si el fichero ya existe y `overwrite` es `false`, no lo modifica y devuelve
/// `ExportOutcome::Exists` con la ruta canónica.
pub fn write_session_path(
    state: &AppState,
    raw_path: &str,
    contents: &str,
    overwrite: bool,
    format: &str,
) -> Result<ExportOutcome, String> {
    let ticket = begin_session_file(state, raw_path, "write", Some(format))?;
    let written = write_text_file(
        state,
        ticket.path.clone(),
        contents.to_string(),
        overwrite,
        ticket.token,
    )?;
    if written {
        Ok(ExportOutcome::Saved(ticket.path))
    } else {
        Ok(ExportOutcome::Exists(ticket.path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-app-session-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn state(label: &str) -> (AppState, PathBuf) {
        let dir = temp_dir(label);
        let state = AppState::load(dir.join("data"));
        (state, dir)
    }

    #[test]
    fn importa_un_json_y_devuelve_la_ruta_canonica() {
        let (state, dir) = state("import");
        let path = dir.join("sesion.json");
        let raw = path.to_string_lossy().into_owned();
        let written = write_session_path(&state, &raw, "{\"ok\":true}", false, "json").unwrap();
        assert_eq!(written, ExportOutcome::Saved(raw.clone()));

        let imported = read_session_path(&state, &raw).unwrap();
        assert_eq!(imported.path, raw);
        assert_eq!(imported.contents, "{\"ok\":true}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn exporta_json_y_markdown_pero_rechaza_extensiones_invalidas() {
        let (state, dir) = state("extensions");
        let json = dir.join("sesion.json");
        let md = dir.join("sesion.md");
        let txt = dir.join("sesion.txt");

        assert_eq!(
            write_session_path(&state, &json.to_string_lossy(), "{}", false, "json").unwrap(),
            ExportOutcome::Saved(json.to_string_lossy().into_owned())
        );
        assert_eq!(
            write_session_path(&state, &md.to_string_lossy(), "# Sesión", false, "markdown")
                .unwrap(),
            ExportOutcome::Saved(md.to_string_lossy().into_owned())
        );
        assert!(
            write_session_path(&state, &txt.to_string_lossy(), "texto", false, "json")
                .unwrap_err()
                .contains(".json")
        );
        assert!(
            read_session_path(&state, &md.to_string_lossy())
                .unwrap_err()
                .contains(".json")
        );
        assert!(write_session_path(&state, "", "{}", false, "json").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_sobrescribe_sin_confirmacion_y_reintenta_con_ticket_nuevo() {
        let (state, dir) = state("overwrite");
        let path = dir.join("sesion.json");
        let raw = path.to_string_lossy().into_owned();
        fs::write(&path, "previo").unwrap();

        let exists = write_session_path(&state, &raw, "nuevo", false, "json").unwrap();
        assert_eq!(exists, ExportOutcome::Exists(raw.clone()));
        assert_eq!(fs::read_to_string(&path).unwrap(), "previo");

        let saved = write_session_path(&state, &raw, "nuevo", true, "json").unwrap();
        assert_eq!(saved, ExportOutcome::Saved(raw));
        assert_eq!(fs::read_to_string(&path).unwrap(), "nuevo");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rechaza_formato_desconocido_y_ruta_relativa() {
        let (state, dir) = state("invalid");
        let path = dir.join("sesion.json");
        let raw = path.to_string_lossy().into_owned();
        assert!(write_session_path(&state, &raw, "{}", false, "pdf").is_err());
        assert!(write_session_path(&state, "relativa.json", "{}", false, "json").is_err());
        assert!(read_session_path(&state, "relativa.json").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn usa_la_ruta_elegida_en_el_dialogo_y_si_no_cae_al_campo_manual() {
        let picked = SessionDialogOutcome::Picked("/tmp/elegida.json".into());
        assert_eq!(
            resolve_path_choice(picked, "/tmp/manual.json"),
            SessionPathChoice::Use("/tmp/elegida.json".into())
        );
        // Si el diálogo no está disponible o falla, el campo manual es el fallback.
        assert_eq!(
            resolve_path_choice(SessionDialogOutcome::Unavailable, "  /tmp/manual.json  "),
            SessionPathChoice::Use("/tmp/manual.json".into())
        );
        assert_eq!(
            resolve_path_choice(SessionDialogOutcome::Unavailable, "   "),
            SessionPathChoice::NeedsManualPath
        );
        // Cancelar no pisa ni usa el campo manual.
        assert_eq!(
            resolve_path_choice(SessionDialogOutcome::Cancelled, "/tmp/manual.json"),
            SessionPathChoice::Cancelled
        );
        // Una ruta vacía del diálogo también cae al fallback manual.
        assert_eq!(
            resolve_path_choice(SessionDialogOutcome::Picked("".into()), "/tmp/manual.json"),
            SessionPathChoice::Use("/tmp/manual.json".into())
        );
    }

    #[test]
    fn filtros_del_dialogo_son_json_para_importar_y_json_o_md_al_exportar() {
        assert_eq!(import_filter().1, &["json"]);
        assert_eq!(export_filter("json").1, "sesion.json");
        assert_eq!(export_filter("json").2, &["json"]);
        assert_eq!(export_filter("markdown").1, "sesion.md");
        assert_eq!(export_filter("markdown").2, &["md"]);
    }

    #[test]
    fn el_ticket_sigue_siendo_de_un_solo_uso() {
        let (state, dir) = state("single-use");
        let path = dir.join("sesion.json");
        let raw = path.to_string_lossy().into_owned();
        fs::write(&path, "{\"ok\":true}").unwrap();

        let ticket = begin_session_file(&state, &raw, "read", None).unwrap();
        assert!(read_text_file(&state, ticket.path.clone(), ticket.token.clone()).is_ok());
        assert!(read_text_file(&state, ticket.path, ticket.token).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
