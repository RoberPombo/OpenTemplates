//! Ajustes globales desde la UI: carga, validación del formulario, guardado y
//! refresco del bootstrap con los valores efectivos.

use crate::core::commands::library;
use crate::core::commands::settings::{get_settings, save_settings as save_settings_command};
use crate::core::model::{AppSettings, Bootstrap};
use crate::core::state::AppState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsForm {
    pub worktrees_root: String,
    pub idle_minutes: String,
}

impl SettingsForm {
    pub fn from_settings(settings: &AppSettings) -> Self {
        Self {
            worktrees_root: settings.worktrees_root.clone().unwrap_or_default(),
            idle_minutes: settings.context_idle_minutes.to_string(),
        }
    }
}

pub struct SettingsSaved {
    pub settings: AppSettings,
    pub bootstrap: Bootstrap,
    pub form: SettingsForm,
}

/// Lee los ajustes actuales y los mapea a los campos de texto de Slint.
pub fn load_settings(state: &AppState) -> SettingsForm {
    SettingsForm::from_settings(&get_settings(state))
}

pub fn parse_idle_minutes(value: &str) -> Result<u32, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("Los minutos de inactividad deben estar entre 1 y 1440".into());
    }
    let minutes: u32 = trimmed
        .parse()
        .map_err(|_| "Los minutos de inactividad deben ser un número entero".to_string())?;
    if !(1..=1440).contains(&minutes) {
        return Err("Los minutos de inactividad deben estar entre 1 y 1440".into());
    }
    Ok(minutes)
}

/// Convierte el formulario en ajustes partiendo del estado guardado para
/// conservar los campos que no edita esta pantalla.
pub fn apply_form(base: &AppSettings, form: &SettingsForm) -> Result<AppSettings, String> {
    let mut settings = base.clone();
    settings.context_idle_minutes = parse_idle_minutes(&form.idle_minutes)?;
    let root = form.worktrees_root.trim();
    settings.worktrees_root = if root.is_empty() {
        None
    } else {
        Some(root.to_string())
    };
    Ok(settings)
}

/// Valida y guarda los ajustes, refresca el bootstrap y devuelve el formulario
/// normalizado con los valores efectivos.
pub fn save_settings(state: &AppState, form: &SettingsForm) -> Result<SettingsSaved, String> {
    let base = get_settings(state);
    let settings = apply_form(&base, form)?;
    let saved = save_settings_command(state, settings)?;
    let bootstrap = library::bootstrap(state);
    let form = SettingsForm::from_settings(&get_settings(state));
    Ok(SettingsSaved {
        settings: saved,
        bootstrap,
        form,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-settings-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn mapea_ajustes_a_formulario_y_refresca_bootstrap() {
        let root = temp_dir("mapeo");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());

        let initial = load_settings(&state);
        assert_eq!(
            initial.worktrees_root,
            state.worktrees_root().to_string_lossy()
        );
        assert_eq!(initial.idle_minutes, "30");

        {
            let mut current = state.settings.lock().unwrap();
            current.default_profile_id = Some("p1".into());
            current.suspend_inactive_contexts = false;
        }
        let custom = root.join("worktrees-extra");
        let form = SettingsForm {
            worktrees_root: format!("  {}  ", custom.display()),
            idle_minutes: " 15 ".into(),
        };
        let saved = save_settings(&state, &form).unwrap();

        assert_eq!(saved.settings.context_idle_minutes, 15);
        assert_eq!(saved.settings.default_profile_id.as_deref(), Some("p1"));
        assert!(!saved.settings.suspend_inactive_contexts);
        assert_eq!(saved.bootstrap.settings.context_idle_minutes, 15);
        assert_eq!(saved.bootstrap.worktrees_root, custom.to_string_lossy());
        assert_eq!(saved.form.worktrees_root, custom.to_string_lossy());
        assert_eq!(saved.form.idle_minutes, "15");
        assert!(custom.is_dir());

        let reloaded = AppState::load(data_dir.clone());
        let form = load_settings(&reloaded);
        assert_eq!(form.worktrees_root, custom.to_string_lossy());
        assert_eq!(form.idle_minutes, "15");

        drop(reloaded);
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn valida_minutos_y_raiz_sin_tocar_los_ajustes_guardados() {
        let root = temp_dir("validacion");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());
        let original = load_settings(&state);

        for invalid in ["", "abc", "0", "1441", "-5"] {
            let form = SettingsForm {
                worktrees_root: original.worktrees_root.clone(),
                idle_minutes: invalid.into(),
            };
            let error = match save_settings(&state, &form) {
                Ok(_) => panic!("no debería guardar minutos inválidos: {invalid:?}"),
                Err(error) => error,
            };
            assert!(error.contains("minutos"), "{invalid:?}: {error}");
        }

        let form = SettingsForm {
            worktrees_root: "relativa".into(),
            idle_minutes: "15".into(),
        };
        let error = match save_settings(&state, &form) {
            Ok(_) => panic!("no debería guardar una raíz relativa"),
            Err(error) => error,
        };
        assert!(error.contains("ruta absoluta"), "{error}");
        assert_eq!(load_settings(&state), original);

        let form = SettingsForm {
            worktrees_root: "   ".into(),
            idle_minutes: "10".into(),
        };
        let saved = save_settings(&state, &form).unwrap();
        assert_eq!(saved.settings.worktrees_root, None);
        assert_eq!(
            saved.bootstrap.worktrees_root,
            state.worktrees_root().to_string_lossy()
        );
        assert_eq!(saved.settings.context_idle_minutes, 10);

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
