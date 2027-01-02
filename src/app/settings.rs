//! Ajustes globales desde la UI: carga, validación del formulario, guardado y
//! refresco del bootstrap con los valores efectivos.

use crate::core::commands::library;
use crate::core::commands::settings::{get_settings, save_settings as save_settings_command};
use crate::core::domain::theme::{
    resolve_theme_selection, resolve_typography,
};
use crate::core::model::{AppSettings, Bootstrap};
use crate::core::state::AppState;

use super::appearance::serialize_typography;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsForm {
    pub worktrees_root: String,
    pub idle_minutes: String,
    pub theme: String,
    pub accent: String,
    pub ui_font: String,
    pub code_font: String,
    pub ui_scale: String,
    pub chat_scale: String,
    pub ui_weight: String,
    pub terminal_size: String,
    pub code_size: String,
    pub notifications: bool,
    pub response_style: String,
    pub response_style_custom: String,
    pub reasoning_variant: String,
}

impl SettingsForm {
    pub fn from_settings(settings: &AppSettings) -> Self {
        let selection =
            resolve_theme_selection(settings.theme.as_deref(), settings.accent.as_deref());
        let typography = resolve_typography(settings.typography.as_deref());
        Self {
            worktrees_root: settings.worktrees_root.clone().unwrap_or_default(),
            idle_minutes: settings.context_idle_minutes.to_string(),
            theme: selection.theme.as_str().to_string(),
            accent: selection.accent.as_str().to_string(),
            ui_font: typography.ui_font.to_string(),
            code_font: typography.code_font.to_string(),
            ui_scale: typography.ui_scale.to_string(),
            chat_scale: typography.chat_scale.to_string(),
            ui_weight: typography.ui_weight.as_str().to_string(),
            terminal_size: typography.terminal_size.to_string(),
            code_size: typography.code_size.to_string(),
            notifications: settings.notifications,
            response_style: crate::core::domain::chat::response_style::normalize_preset(
                settings.response_style.as_deref(),
            )
            .to_string(),
            response_style_custom: settings.response_style_custom.clone().unwrap_or_default(),
            reasoning_variant: crate::core::domain::chat::reasoning_variant::normalize(
                settings.reasoning_variant.as_deref(),
            )
            .to_string(),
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

fn form_number(value: &str) -> serde_json::Value {
    value
        .trim()
        .parse::<i64>()
        .map(serde_json::Value::from)
        .unwrap_or(serde_json::Value::Null)
}

fn typography_from_form(form: &SettingsForm) -> String {
    let raw = serde_json::json!({
        "uiFont": form.ui_font.trim(),
        "codeFont": form.code_font.trim(),
        "uiScale": form_number(&form.ui_scale),
        "chatScale": form_number(&form.chat_scale),
        "uiWeight": form.ui_weight.trim(),
        "terminalSize": form_number(&form.terminal_size),
        "codeSize": form_number(&form.code_size),
    });
    let resolved = resolve_typography(Some(&raw.to_string()));
    serialize_typography(&resolved)
}

/// Copia los ajustes visuales del formulario sobre los guardados, sin tocar
/// los campos no relacionados (útil para previsualizar sin guardar).
pub fn preview_settings(base: &AppSettings, form: &SettingsForm) -> AppSettings {
    let mut settings = base.clone();
    let selection = resolve_theme_selection(Some(&form.theme), Some(&form.accent));
    settings.theme = Some(selection.theme.as_str().to_string());
    settings.accent = Some(selection.accent.as_str().to_string());
    settings.typography = Some(typography_from_form(form));
    settings
}

/// Convierte el formulario en ajustes partiendo del estado guardado para
/// conservar los campos que no edita esta pantalla.
pub fn apply_form(base: &AppSettings, form: &SettingsForm) -> Result<AppSettings, String> {
    let mut settings = preview_settings(base, form);
    settings.context_idle_minutes = parse_idle_minutes(&form.idle_minutes)?;
    settings.notifications = form.notifications;
    let style = crate::core::domain::chat::response_style::normalize_preset(Some(
        form.response_style.as_str(),
    ));
    settings.response_style = (style != crate::core::domain::chat::response_style::STYLE_NONE)
        .then(|| style.to_string());
    let custom = form.response_style_custom.trim();
    settings.response_style_custom = (!custom.is_empty()).then(|| custom.to_string());
    let variant = crate::core::domain::chat::reasoning_variant::selected(Some(
        form.reasoning_variant.as_str(),
    ));
    settings.reasoning_variant = variant.map(str::to_string);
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

    fn form_with(original: &SettingsForm, worktrees_root: &str, idle_minutes: &str) -> SettingsForm {
        SettingsForm {
            worktrees_root: worktrees_root.to_string(),
            idle_minutes: idle_minutes.to_string(),
            ..original.clone()
        }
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
        assert_eq!(initial.theme, "dark");
        assert_eq!(initial.accent, "verde");
        assert_eq!(initial.ui_font, "inter");
        assert_eq!(initial.ui_scale, "100");

        {
            let mut current = state.settings.lock().unwrap();
            current.default_profile_id = Some("p1".into());
            current.suspend_inactive_contexts = false;
        }
        let custom = root.join("worktrees-extra");
        let form = SettingsForm {
            worktrees_root: format!("  {}  ", custom.display()),
            idle_minutes: " 15 ".into(),
            ..initial.clone()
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
            let form = form_with(&original, &original.worktrees_root, invalid);
            let error = match save_settings(&state, &form) {
                Ok(_) => panic!("no debería guardar minutos inválidos: {invalid:?}"),
                Err(error) => error,
            };
            assert!(error.contains("minutos"), "{invalid:?}: {error}");
        }

        let form = form_with(&original, "relativa", "15");
        let error = match save_settings(&state, &form) {
            Ok(_) => panic!("no debería guardar una raíz relativa"),
            Err(error) => error,
        };
        assert!(error.contains("ruta absoluta"), "{error}");
        assert_eq!(load_settings(&state), original);

        let form = form_with(&original, "   ", "10");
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

    #[test]
    fn persiste_tema_acento_y_tipografia_normalizados() {
        let root = temp_dir("apariencia");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());
        let original = load_settings(&state);
        let form = SettingsForm {
            theme: "light".into(),
            accent: "azul".into(),
            ui_font: "roboto".into(),
            code_font: "fira".into(),
            ui_scale: "999".into(),
            chat_scale: "110".into(),
            ui_weight: "intense".into(),
            terminal_size: "18".into(),
            code_size: "14".into(),
            ..original
        };
        let saved = save_settings(&state, &form).unwrap();
        assert_eq!(saved.form.theme, "light");
        assert_eq!(saved.form.accent, "azul");
        assert_eq!(saved.form.ui_font, "roboto");
        assert_eq!(saved.form.code_font, "fira");
        assert_eq!(saved.form.ui_scale, "130");
        assert_eq!(saved.form.chat_scale, "110");
        assert_eq!(saved.form.ui_weight, "intense");
        assert_eq!(saved.form.terminal_size, "18");
        assert_eq!(saved.form.code_size, "14");
        assert_eq!(saved.bootstrap.settings.theme.as_deref(), Some("light"));
        assert_eq!(saved.bootstrap.settings.accent.as_deref(), Some("azul"));
        assert!(saved.bootstrap.settings.typography.is_some());

        let reloaded = AppState::load(data_dir.clone());
        let form = load_settings(&reloaded);
        assert_eq!(form.theme, "light");
        assert_eq!(form.accent, "azul");
        assert_eq!(form.ui_font, "roboto");
        assert_eq!(form.ui_scale, "130");

        drop(reloaded);
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
