//! Arranque a nivel de sistema: resolución del directorio de datos de la app
//! y migración desde el identificador anterior de OpenConf.

use std::fs;
use std::path::{Path, PathBuf};

/// Identificador actual de la app; define el nombre de su carpeta de datos.
pub const APP_IDENTIFIER: &str = "com.alukard.opentemplates";
/// Identificador con el que se publicó la app antes de llamarse OpenTemplates.
pub const LEGACY_IDENTIFIER: &str = "com.alukard.openconf";

pub fn data_dir_in(base: &Path) -> PathBuf {
    base.join(APP_IDENTIFIER)
}

/// Mueve el directorio de datos de la versión anterior al actual la primera vez
/// que arranca con el identificador nuevo, para no perder workspaces ni ajustes.
pub fn migrate_legacy_data_dir(data_dir: &Path) {
    if data_dir.exists() {
        return;
    }
    let Some(parent) = data_dir.parent() else {
        return;
    };
    let legacy = parent.join(LEGACY_IDENTIFIER);
    if !legacy.is_dir() {
        return;
    }
    if let Err(err) = fs::rename(&legacy, data_dir) {
        eprintln!(
            "[opentemplates] no se pudo migrar {} a {}: {err}",
            legacy.display(),
            data_dir.display()
        );
    }
}

/// Resuelve el data dir dentro de una base concreta, migra el legado si toca y
/// garantiza que la carpeta exista.
pub fn prepare_data_dir_in(base: &Path) -> Result<PathBuf, String> {
    let data_dir = data_dir_in(base);
    migrate_legacy_data_dir(&data_dir);
    fs::create_dir_all(&data_dir)
        .map_err(|err| format!("No se pudo crear {}: {err}", data_dir.display()))?;
    Ok(data_dir)
}

/// Resuelve el data dir real de la plataforma (equivalente al `app_data_dir`
/// de Tauri) y lo prepara para su uso.
pub fn prepare_data_dir() -> Result<PathBuf, String> {
    let base = dirs::data_dir()
        .ok_or_else(|| "No se pudo resolver la carpeta de datos de la app".to_string())?;
    prepare_data_dir_in(&base)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "opentemplates-boot-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn migra_el_directorio_de_datos_anterior() {
        let root = temp_root("migra");
        let legacy = root.join(LEGACY_IDENTIFIER);
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("workspaces.json"), "[]").unwrap();

        let data_dir = prepare_data_dir_in(&root).unwrap();

        assert_eq!(data_dir, root.join(APP_IDENTIFIER));
        assert!(data_dir.join("workspaces.json").exists());
        assert!(!legacy.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn no_toca_el_directorio_actual_si_ya_existe() {
        let root = temp_root("existente");
        let legacy = root.join(LEGACY_IDENTIFIER);
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("workspaces.json"), "[\"viejo\"]").unwrap();
        let data_dir = root.join(APP_IDENTIFIER);
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(data_dir.join("workspaces.json"), "[\"nuevo\"]").unwrap();

        let prepared = prepare_data_dir_in(&root).unwrap();

        assert_eq!(prepared, data_dir);
        assert_eq!(
            fs::read_to_string(data_dir.join("workspaces.json")).unwrap(),
            "[\"nuevo\"]"
        );
        assert!(legacy.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn crea_el_directorio_si_no_hay_legado() {
        let root = temp_root("limpio");
        let data_dir = prepare_data_dir_in(&root).unwrap();
        assert_eq!(data_dir, data_dir_in(&root));
        assert!(data_dir.is_dir());
        fs::remove_dir_all(&root).unwrap();
    }
}
