//! Import/export de ficheros de sesión desde la UI.
//!
//! Slint no ofrece diálogo nativo de ficheros, así que la ruta absoluta la
//! escribe el usuario. Igual que el flujo Tauri, cada operación empieza pidiendo
//! un ticket de un solo uso a `begin_session_file` y luego llama a
//! `read_text_file` o `write_text_file` con ese ticket.
//!
//! Si el fichero ya existe, la primera escritura devuelve `Exists` sin tocar
//! nada; la UI pide confirmación y reintenta con `overwrite = true`, lo que
//! vuelve a pasar por `begin_session_file` y emite un ticket nuevo.

use crate::core::commands::session_files::{begin_session_file, read_text_file, write_text_file};
use crate::core::state::AppState;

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
}
