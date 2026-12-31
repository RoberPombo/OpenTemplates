//! Tema, acento y tipografía: resuelve los ajustes persistidos con el dominio
//! de `core::domain::theme` y los aplica a las propiedades globales de Slint.

use slint::{Color, ComponentHandle};

use crate::core::domain::theme::{
    ThemeSelection, ThemeToken, ThemeTokens, TypographySettings, resolve_theme_selection,
    resolve_typography, theme_tokens, typography_style,
};
use crate::core::model::AppSettings;
use crate::{AppWindow, Theme, Typography};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appearance {
    pub selection: ThemeSelection,
    pub tokens: ThemeTokens,
    pub typography: TypographySettings,
}

/// Valores ya resueltos para el global `Theme` de Slint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeColors {
    pub background: String,
    pub background_deep: String,
    pub panel: String,
    pub surface_2: String,
    pub surface_hover: String,
    pub surface_pressed: String,
    pub surface_active: String,
    pub input: String,
    pub sidebar_from: String,
    pub sidebar_to: String,
    pub border: String,
    pub line_soft: String,
    pub line_strong: String,
    pub border_hover: String,
    pub border_focus: String,
    pub text: String,
    pub text_strong: String,
    pub text_secondary: String,
    pub text_muted: String,
    pub text_muted_2: String,
    pub placeholder: String,
    pub accent: String,
    pub accent_pressed: String,
    pub accent_text: String,
    pub accent_soft: String,
    pub accent_border: String,
    pub success_text: String,
    pub danger: String,
    pub danger_text: String,
    pub danger_soft: String,
    pub danger_border: String,
    pub warning: String,
    pub warning_text: String,
    pub warning_soft: String,
    pub warning_border: String,
    pub info_border: String,
    pub overlay: String,
}

/// Valores escalares y familias ya listos para el global `Typography`.
#[derive(Debug, Clone, PartialEq)]
pub struct TypographyValues {
    pub ui_font: String,
    pub code_font: String,
    pub ui_scale: f32,
    pub chat_scale: f32,
    pub ui_weight: i32,
    pub terminal_size: f32,
    pub code_size: f32,
}

pub fn resolve_appearance(settings: &AppSettings) -> Appearance {
    let selection = resolve_theme_selection(settings.theme.as_deref(), settings.accent.as_deref());
    let tokens = theme_tokens(selection.theme, selection.accent);
    let typography = resolve_typography(settings.typography.as_deref());
    Appearance {
        selection,
        tokens,
        typography,
    }
}

/// Defecto sin ajustes guardados: oscuro, acento verde y tipografía estándar.
pub fn default_selection() -> ThemeSelection {
    resolve_theme_selection(None, None)
}

pub fn theme_colors(tokens: &ThemeTokens) -> ThemeColors {
    ThemeColors {
        background: tokens.get(ThemeToken::Bg).to_string(),
        background_deep: tokens.get(ThemeToken::BgDeep).to_string(),
        panel: tokens.get(ThemeToken::Surface).to_string(),
        surface_2: tokens.get(ThemeToken::Surface2).to_string(),
        surface_hover: tokens.get(ThemeToken::SurfaceHover).to_string(),
        surface_pressed: tokens.get(ThemeToken::Surface4).to_string(),
        surface_active: tokens.get(ThemeToken::SurfaceActive).to_string(),
        input: tokens.get(ThemeToken::Field).to_string(),
        sidebar_from: tokens.get(ThemeToken::SidebarFrom).to_string(),
        sidebar_to: tokens.get(ThemeToken::SidebarTo).to_string(),
        border: tokens.get(ThemeToken::Line).to_string(),
        line_soft: tokens.get(ThemeToken::LineSoft).to_string(),
        line_strong: tokens.get(ThemeToken::LineStrong).to_string(),
        border_hover: tokens.get(ThemeToken::LineHover).to_string(),
        border_focus: tokens.get(ThemeToken::AccentBorder).to_string(),
        text: tokens.get(ThemeToken::Text).to_string(),
        text_strong: tokens.get(ThemeToken::TextStrong).to_string(),
        text_secondary: tokens.get(ThemeToken::TextSoft).to_string(),
        text_muted: tokens.get(ThemeToken::Muted).to_string(),
        text_muted_2: tokens.get(ThemeToken::Muted2).to_string(),
        placeholder: tokens.get(ThemeToken::Faint).to_string(),
        accent: tokens.get(ThemeToken::Accent).to_string(),
        accent_pressed: tokens.get(ThemeToken::AccentDeep).to_string(),
        accent_text: tokens.get(ThemeToken::OnAccent).to_string(),
        accent_soft: tokens.get(ThemeToken::AccentSoft).to_string(),
        accent_border: tokens.get(ThemeToken::AccentBorder).to_string(),
        success_text: tokens.get(ThemeToken::SuccessTextStrong).to_string(),
        danger: tokens.get(ThemeToken::Danger).to_string(),
        danger_text: tokens.get(ThemeToken::DangerText).to_string(),
        danger_soft: mix_hex(
            tokens.get(ThemeToken::Bg),
            tokens.get(ThemeToken::Danger),
            0.14,
        ),
        danger_border: tokens.get(ThemeToken::DangerBorder).to_string(),
        warning: tokens.get(ThemeToken::Warning).to_string(),
        warning_text: tokens.get(ThemeToken::WarningText).to_string(),
        warning_soft: tokens.get(ThemeToken::WarningSoft).to_string(),
        warning_border: tokens.get(ThemeToken::WarningBorder).to_string(),
        info_border: tokens.get(ThemeToken::InfoBorder).to_string(),
        overlay: tokens.get(ThemeToken::Overlay).to_string(),
    }
}

pub fn typography_values(settings: &TypographySettings) -> TypographyValues {
    let style = typography_style(settings);
    let float = |key: &str| style.get(key).and_then(|value| value.parse().ok()).unwrap_or(1.0);
    let pixels = |key: &str| {
        style
            .get(key)
            .and_then(|value| value.strip_suffix("px"))
            .and_then(|value| value.parse().ok())
            .unwrap_or(12.0)
    };
    let weight = style
        .get("--ui-font-weight")
        .and_then(|value| value.parse().ok())
        .unwrap_or(400);
    TypographyValues {
        ui_font: slint_font_family(
            style
                .get("--font-ui")
                .map(String::as_str)
                .unwrap_or("Inter"),
        ),
        code_font: slint_font_family(
            style
                .get("--font-code")
                .map(String::as_str)
                .unwrap_or("monospace"),
        ),
        ui_scale: float("--ui-font-scale"),
        chat_scale: float("--chat-font-scale"),
        ui_weight: weight,
        terminal_size: pixels("--terminal-font-size"),
        code_size: pixels("--code-font-size"),
    }
}

/// Slint usa un único nombre de familia, no la pila CSS completa.
fn slint_font_family(stack: &str) -> String {
    let is_generic = |name: &str| {
        matches!(
            name,
            "ui-sans-serif"
                | "ui-monospace"
                | "system-ui"
                | "-apple-system"
                | "sans-serif"
                | "monospace"
        )
    };
    for part in stack.split(',') {
        let family = part.trim().trim_matches('"').trim_matches('\'');
        if !family.is_empty() && !is_generic(family) {
            return family.to_string();
        }
    }
    stack
        .split(',')
        .next()
        .unwrap_or("sans-serif")
        .trim()
        .trim_matches('"')
        .to_string()
}

fn parse_hex(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().strip_prefix('#')?;
    if hex.len() == 3 {
        let channel = |idx: usize| {
            u8::from_str_radix(&hex[idx..=idx], 16)
                .ok()
                .map(|value| value * 17)
        };
        return Some([channel(0)?, channel(1)?, channel(2)?]);
    }
    if hex.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ])
}

/// Mezcla `foreground` sobre `background` con el peso indicado (0..=1).
pub fn mix_hex(background: &str, foreground: &str, weight: f64) -> String {
    let (Some(background), Some(foreground)) = (parse_hex(background), parse_hex(foreground))
    else {
        return background.to_string();
    };
    let weight = weight.clamp(0.0, 1.0);
    let channel = |a: u8, b: u8| -> u8 {
        (a as f64 * (1.0 - weight) + b as f64 * weight)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(background[0], foreground[0]),
        channel(background[1], foreground[1]),
        channel(background[2], foreground[2])
    )
}

/// Convierte un color hex o `rgba(...)` del dominio a `slint::Color`.
pub fn parse_color(value: &str) -> Color {
    let trimmed = value.trim();
    if let Some(hex) = parse_hex(trimmed) {
        return Color::from_rgb_u8(hex[0], hex[1], hex[2]);
    }
    if let Some(inner) = trimmed
        .strip_prefix("rgba(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4 {
            let channel = |value: &str| value.parse::<f64>().ok().map(|v| v.clamp(0.0, 255.0));
            if let (Some(r), Some(g), Some(b), Some(a)) = (
                channel(parts[0]),
                channel(parts[1]),
                channel(parts[2]),
                parts[3].parse::<f64>().ok(),
            ) {
                return Color::from_argb_u8(
                    (a.clamp(0.0, 1.0) * 255.0).round() as u8,
                    r.round() as u8,
                    g.round() as u8,
                    b.round() as u8,
                );
            }
        }
    }
    Color::from_rgb_u8(0, 0, 0)
}

/// Aplica tema, acento y tipografía de los ajustes a la ventana. Solo hilo UI.
pub fn apply_appearance(app: &AppWindow, settings: &AppSettings) {
    let appearance = resolve_appearance(settings);
    let colors = theme_colors(&appearance.tokens);
    let theme = app.global::<Theme>();
    theme.set_background(parse_color(&colors.background));
    theme.set_background_deep(parse_color(&colors.background_deep));
    theme.set_panel(parse_color(&colors.panel));
    theme.set_surface_2(parse_color(&colors.surface_2));
    theme.set_surface_hover(parse_color(&colors.surface_hover));
    theme.set_surface_pressed(parse_color(&colors.surface_pressed));
    theme.set_surface_active(parse_color(&colors.surface_active));
    theme.set_input(parse_color(&colors.input));
    theme.set_sidebar_from(parse_color(&colors.sidebar_from));
    theme.set_sidebar_to(parse_color(&colors.sidebar_to));
    theme.set_border(parse_color(&colors.border));
    theme.set_line_soft(parse_color(&colors.line_soft));
    theme.set_line_strong(parse_color(&colors.line_strong));
    theme.set_border_hover(parse_color(&colors.border_hover));
    theme.set_border_focus(parse_color(&colors.border_focus));
    theme.set_text(parse_color(&colors.text));
    theme.set_text_strong(parse_color(&colors.text_strong));
    theme.set_text_secondary(parse_color(&colors.text_secondary));
    theme.set_text_muted(parse_color(&colors.text_muted));
    theme.set_text_muted_2(parse_color(&colors.text_muted_2));
    theme.set_placeholder(parse_color(&colors.placeholder));
    theme.set_accent(parse_color(&colors.accent));
    theme.set_accent_pressed(parse_color(&colors.accent_pressed));
    theme.set_accent_text(parse_color(&colors.accent_text));
    theme.set_accent_soft(parse_color(&colors.accent_soft));
    theme.set_accent_border(parse_color(&colors.accent_border));
    theme.set_success_text(parse_color(&colors.success_text));
    theme.set_danger(parse_color(&colors.danger));
    theme.set_danger_text(parse_color(&colors.danger_text));
    theme.set_danger_soft(parse_color(&colors.danger_soft));
    theme.set_danger_border(parse_color(&colors.danger_border));
    theme.set_warning(parse_color(&colors.warning));
    theme.set_warning_text(parse_color(&colors.warning_text));
    theme.set_warning_soft(parse_color(&colors.warning_soft));
    theme.set_warning_border(parse_color(&colors.warning_border));
    theme.set_info_border(parse_color(&colors.info_border));
    theme.set_overlay(parse_color(&colors.overlay));

    let typography = typography_values(&appearance.typography);
    let global = app.global::<Typography>();
    global.set_ui_font(typography.ui_font.into());
    global.set_code_font(typography.code_font.into());
    global.set_ui_scale(typography.ui_scale);
    global.set_chat_scale(typography.chat_scale);
    global.set_ui_weight(typography.ui_weight);
    global.set_terminal_size(typography.terminal_size);
    global.set_code_size(typography.code_size);
}

/// Serializa la tipografía resuelta al formato JSON que lee el dominio.
pub fn serialize_typography(settings: &TypographySettings) -> String {
    serde_json::json!({
        "uiFont": settings.ui_font,
        "codeFont": settings.code_font,
        "uiScale": settings.ui_scale,
        "chatScale": settings.chat_scale,
        "uiWeight": settings.ui_weight.as_str(),
        "terminalSize": settings.terminal_size,
        "codeSize": settings.code_size,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::theme::{
        AccentId, DEFAULT_ACCENT, DEFAULT_THEME, ThemeId, TypographyWeight,
    };

    #[test]
    fn sin_ajustes_mantiene_oscuro_y_verde_por_defecto() {
        let appearance = resolve_appearance(&AppSettings::default());
        assert_eq!(appearance.selection.theme, DEFAULT_THEME);
        assert_eq!(appearance.selection.accent, DEFAULT_ACCENT);
        let colors = theme_colors(&appearance.tokens);
        assert_eq!(colors.background, "#0b0e12");
        assert_eq!(colors.accent, "#3ddc97");
        assert_eq!(colors.text, "#e7edf4");
        assert_eq!(colors.panel, "#11161c");
        assert_eq!(appearance.typography, TypographySettings::default());
    }

    #[test]
    fn resuelve_tema_claro_y_acento_azul_desde_ajustes() {
        let settings = AppSettings {
            theme: Some("light".into()),
            accent: Some("azul".into()),
            ..AppSettings::default()
        };
        let appearance = resolve_appearance(&settings);
        assert_eq!(appearance.selection.theme, ThemeId::Light);
        assert_eq!(appearance.selection.accent, AccentId::Azul);

        let colors = theme_colors(&appearance.tokens);
        let tokens = theme_tokens(ThemeId::Light, AccentId::Azul);
        assert_eq!(colors.background, tokens.get(ThemeToken::Bg));
        assert_eq!(colors.accent, tokens.get(ThemeToken::Accent));
    }

    #[test]
    fn valores_invalidos_de_ajustes_caen_a_los_por_defecto() {
        let settings = AppSettings {
            theme: Some("neon".into()),
            accent: Some("rosa".into()),
            typography: Some("{roto".into()),
            ..AppSettings::default()
        };
        let appearance = resolve_appearance(&settings);
        assert_eq!(appearance.selection, default_selection());
        assert_eq!(appearance.typography, TypographySettings::default());
    }

    #[test]
    fn mapea_tipografia_a_valores_de_slint() {
        let settings = TypographySettings {
            ui_font: "roboto",
            code_font: "fira",
            ui_scale: 115,
            chat_scale: 125,
            ui_weight: TypographyWeight::Intense,
            terminal_size: 18,
            code_size: 14,
        };
        let values = typography_values(&settings);
        assert_eq!(values.ui_font, "Roboto");
        assert_eq!(values.code_font, "Fira Code");
        assert!((values.ui_scale - 1.15).abs() < f32::EPSILON);
        assert!((values.chat_scale - 1.25).abs() < f32::EPSILON);
        assert_eq!(values.ui_weight, 500);
        assert_eq!(values.terminal_size, 18.0);
        assert_eq!(values.code_size, 14.0);
    }

    #[test]
    fn mix_y_parseo_de_colores() {
        assert_eq!(mix_hex("#000000", "#ffffff", 0.5), "#808080");
        assert_eq!(parse_color("#0b0e12").to_argb_u8().alpha, 255);
        let rgba = parse_color("rgba(3, 6, 9, 0.5)").to_argb_u8();
        assert_eq!((rgba.red, rgba.green, rgba.blue), (3, 6, 9));
        assert!(rgba.alpha > 120 && rgba.alpha < 135);
    }

    #[test]
    fn serializa_tipografia_resoluble_por_el_dominio() {
        let settings = resolve_typography(Some(
            r#"{"uiFont":"ubuntu","codeFont":"menlo","uiScale":110,"uiWeight":"balanced"}"#,
        ));
        let raw = serialize_typography(&settings);
        assert_eq!(resolve_typography(Some(&raw)), settings);
    }
}
