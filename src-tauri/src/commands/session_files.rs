//! Ficheros de sesión: tickets nativos de un solo uso, import/export y text planos.

use crate::state::{AppState, SessionFileMode};
use std::fs;
use std::path::{Component, Path, PathBuf};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

// ---------------------------------------------------------------------------
// Ficheros de sesión
// ---------------------------------------------------------------------------

/// Tope de escritura y lectura: un export con muchas herramientas crece, pero
/// no debe permitir cargar ni volcar un fichero arbitrario en memoria.
pub(crate) const SESSION_FILE_MAX_BYTES: u64 = 32 * 1024 * 1024;

/// Ticket devuelto al abrir el diálogo nativo. La ruta es la canónica y el
/// token solo autoriza una operación sobre esa ruta exacta.
#[derive(Debug, serde::Serialize)]
pub struct SessionFileTicket {
    path: String,
    token: String,
}

/// Formato de exportación que el diálogo nativo debe ofrecer al guardar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionFileFormat {
    Json,
    Markdown,
}

impl SessionFileFormat {
    pub(crate) fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw {
            None | Some("json") => Ok(Self::Json),
            Some("markdown") => Ok(Self::Markdown),
            Some(other) => Err(format!("Formato de sesión desconocido: {other}")),
        }
    }
}

pub(crate) fn session_file_extension_ok(path: &Path, mode: SessionFileMode) -> bool {
    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    match mode {
        SessionFileMode::Read => ext.eq_ignore_ascii_case("json"),
        SessionFileMode::Write => {
            ext.eq_ignore_ascii_case("json") || ext.eq_ignore_ascii_case("md")
        }
    }
}

pub(crate) fn reject_symlink(path: &Path) -> Result<(), String> {
    if fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
    {
        return Err("No se permiten enlaces simbólicos para los ficheros de sesión".into());
    }
    Ok(())
}

/// Valida la ruta cruda y devuelve la ruta canónica que se usará de verdad.
///
/// Se exige ruta absoluta, extensión `.json` (o `.md` al exportar) y ningún componente `..`. Para
/// lectura se resuelve el fichero completo (que debe existir y no ser un
/// enlace simbólico); para escritura se resuelve la carpeta padre y se une el
/// nombre, de modo que la ruta devuelta no pueda salirse de esa carpeta.
pub(crate) fn resolve_session_file(raw: &str, mode: SessionFileMode) -> Result<PathBuf, String> {
    if raw.trim().is_empty() {
        return Err("La ruta del archivo está vacía".into());
    }
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err("La ruta del archivo debe ser absoluta".into());
    }
    if path
        .components()
        .any(|component| component == Component::ParentDir)
    {
        return Err("La ruta del archivo no puede contener '..'".into());
    }
    if !session_file_extension_ok(&path, mode) {
        return Err(match mode {
            SessionFileMode::Read => "El archivo debe tener extensión .json".into(),
            SessionFileMode::Write => "El archivo debe tener extensión .json o .md".into(),
        });
    }

    match mode {
        SessionFileMode::Read => {
            let metadata = fs::symlink_metadata(&path)
                .map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
            reject_symlink(&path)?;
            if !metadata.file_type().is_file() {
                return Err("El archivo de sesión no es un fichero regular".into());
            }
            fs::canonicalize(&path)
                .map_err(|e| format!("No se pudo resolver {}: {e}", path.display()))
        }
        SessionFileMode::Write => {
            let parent = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .ok_or_else(|| format!("La ruta {} no tiene carpeta padre", path.display()))?;
            let name = path
                .file_name()
                .ok_or_else(|| format!("La ruta {} no tiene nombre de archivo", path.display()))?;
            let canonical_parent = fs::canonicalize(parent)
                .map_err(|e| format!("No se pudo resolver {}: {e}", parent.display()))?;
            let target = canonical_parent.join(name);
            match fs::symlink_metadata(&target) {
                Ok(metadata) => {
                    if metadata.file_type().is_symlink() {
                        return Err(
                            "No se permiten enlaces simbólicos para los ficheros de sesión".into(),
                        );
                    }
                    if !metadata.file_type().is_file() {
                        return Err("El archivo de sesión no es un fichero regular".into());
                    }
                    fs::canonicalize(&target)
                        .map_err(|e| format!("No se pudo resolver {}: {e}", target.display()))
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(target),
                Err(err) => Err(format!("No se pudo leer {}: {err}", target.display())),
            }
        }
    }
}

/// Abre el diálogo nativo desde Rust y emite el ticket de un solo uso. El
/// webview nunca elige la ruta: solo recibe la que el usuario confirmó.
#[tauri::command]
pub async fn begin_session_file(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: String,
    suggested_name: Option<String>,
    format: Option<String>,
) -> Result<Option<SessionFileTicket>, String> {
    let mode = SessionFileMode::parse(&mode)
        .ok_or_else(|| "Modo de fichero de sesión desconocido".to_string())?;
    let format = SessionFileFormat::parse(format.as_deref())?;

    let (filter_name, extensions, title) = match (mode, format) {
        (SessionFileMode::Read, _) => ("Sesión de OpenTemplates", vec!["json"], "Importar sesión"),
        (SessionFileMode::Write, SessionFileFormat::Json) => {
            ("Sesión de OpenTemplates", vec!["json"], "Exportar sesión")
        }
        (SessionFileMode::Write, SessionFileFormat::Markdown) => {
            ("Markdown", vec!["md"], "Exportar sesión como Markdown")
        }
    };
    let builder = app.dialog().file().add_filter(filter_name, &extensions);
    let builder = match mode {
        SessionFileMode::Read => builder.set_title(title),
        SessionFileMode::Write => {
            let builder = builder.set_title(title);
            let suggested = suggested_name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .and_then(|name| Path::new(name).file_name())
                .map(|name| name.to_string_lossy().into_owned());
            match suggested {
                Some(name) => builder.set_file_name(name),
                None => builder,
            }
        }
    };

    let picked = match mode {
        SessionFileMode::Read => builder.blocking_pick_file(),
        SessionFileMode::Write => builder.blocking_save_file(),
    };
    let Some(picked) = picked else {
        return Ok(None);
    };
    let picked = picked
        .into_path()
        .map_err(|e| format!("Ruta no válida: {e}"))?;
    let raw = picked.to_string_lossy();
    let path = resolve_session_file(&raw, mode)?;
    let token = state.issue_session_ticket(mode, path.clone())?;
    Ok(Some(SessionFileTicket {
        path: path.to_string_lossy().into_owned(),
        token,
    }))
}

pub(crate) fn write_session_file(
    state: &AppState,
    path: &str,
    contents: &str,
    overwrite: bool,
    token: &str,
) -> Result<bool, String> {
    if contents.len() as u64 > SESSION_FILE_MAX_BYTES {
        return Err(format!(
            "El archivo supera el máximo de {} MiB",
            SESSION_FILE_MAX_BYTES / (1024 * 1024)
        ));
    }
    let resolved = resolve_session_file(path, SessionFileMode::Write)?;
    state.consume_session_ticket(token, SessionFileMode::Write, &resolved)?;
    if resolved.exists() && !overwrite {
        return Ok(false);
    }
    fs::write(&resolved, contents)
        .map_err(|e| format!("No se pudo escribir {}: {e}", resolved.display()))?;
    Ok(true)
}

pub(crate) fn read_session_file(
    state: &AppState,
    path: &str,
    token: &str,
) -> Result<String, String> {
    let resolved = resolve_session_file(path, SessionFileMode::Read)?;
    state.consume_session_ticket(token, SessionFileMode::Read, &resolved)?;
    let metadata = fs::metadata(&resolved)
        .map_err(|e| format!("No se pudo leer {}: {e}", resolved.display()))?;
    if metadata.len() > SESSION_FILE_MAX_BYTES {
        return Err(format!(
            "El archivo supera el máximo de {} MiB",
            SESSION_FILE_MAX_BYTES / (1024 * 1024)
        ));
    }
    fs::read_to_string(&resolved)
        .map_err(|e| format!("No se pudo leer {}: {e}", resolved.display()))
}

/// Escribe un export de sesión. Devuelve `false` si el fichero ya existe y no
/// se pidió sobrescribir: el frontend pregunta y reintenta con una nueva
/// elección en el diálogo (y por tanto un nuevo token).
#[tauri::command]
pub fn write_text_file(
    state: State<'_, AppState>,
    path: String,
    contents: String,
    overwrite: bool,
    token: String,
) -> Result<bool, String> {
    write_session_file(&state, &path, &contents, overwrite, &token)
}

/// Lee un export de sesión. La ruta y el token deben ser los que emitió Rust
/// al abrir el diálogo nativo.
#[tauri::command]
pub fn read_text_file(
    state: State<'_, AppState>,
    path: String,
    token: String,
) -> Result<String, String> {
    read_session_file(&state, &path, &token)
}
