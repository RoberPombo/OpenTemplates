//! Tipografía de la instalación, portada de
//! `OpenConfApp/src/domain/theme/typography.ts`.
//!
//! Familias, escala de la interfaz, escala del chat, grosor base y tamaños del
//! terminal y del código. Es una preferencia puramente visual; el dominio
//! resuelve valores válidos y produce las custom properties que aplica la capa
//! de presentación.

use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontOption {
    pub id: &'static str,
    pub label: &'static str,
    pub stack: &'static str,
}

pub const UI_FONTS: &[FontOption] = &[
    FontOption {
        id: "inter",
        label: "Inter",
        stack: "\"Inter\", ui-sans-serif, system-ui, -apple-system, \"Segoe UI\", sans-serif",
    },
    FontOption {
        id: "system",
        label: "Sistema",
        stack: "ui-sans-serif, system-ui, -apple-system, \"Segoe UI\", sans-serif",
    },
    FontOption {
        id: "roboto",
        label: "Roboto",
        stack: "\"Roboto\", \"Inter\", ui-sans-serif, system-ui, sans-serif",
    },
    FontOption {
        id: "noto",
        label: "Noto Sans",
        stack: "\"Noto Sans\", ui-sans-serif, system-ui, sans-serif",
    },
    FontOption {
        id: "dejavu",
        label: "DejaVu Sans",
        stack: "\"DejaVu Sans\", ui-sans-serif, system-ui, sans-serif",
    },
    FontOption {
        id: "ubuntu",
        label: "Ubuntu",
        stack: "\"Ubuntu\", ui-sans-serif, system-ui, sans-serif",
    },
];

pub const CODE_FONTS: &[FontOption] = &[
    FontOption {
        id: "system",
        label: "Monoespaciada del sistema",
        stack: "ui-monospace, \"SFMono-Regular\", Menlo, monospace",
    },
    FontOption {
        id: "fira",
        label: "Fira Code",
        stack: "\"Fira Code\", ui-monospace, \"SFMono-Regular\", Menlo, monospace",
    },
    FontOption {
        id: "jetbrains",
        label: "JetBrains Mono",
        stack: "\"JetBrains Mono\", ui-monospace, \"SFMono-Regular\", Menlo, monospace",
    },
    FontOption {
        id: "cascadia",
        label: "Cascadia Code",
        stack: "\"Cascadia Code\", ui-monospace, \"SFMono-Regular\", Menlo, monospace",
    },
    FontOption {
        id: "source-code-pro",
        label: "Source Code Pro",
        stack: "\"Source Code Pro\", ui-monospace, \"SFMono-Regular\", Menlo, monospace",
    },
    FontOption {
        id: "dejavu-mono",
        label: "DejaVu Sans Mono",
        stack: "\"DejaVu Sans Mono\", ui-monospace, monospace",
    },
    FontOption {
        id: "menlo",
        label: "Menlo",
        stack: "Menlo, ui-monospace, \"SFMono-Regular\", monospace",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypographyWeight {
    Normal,
    Balanced,
    Intense,
}

impl TypographyWeight {
    pub const ALL: [TypographyWeight; 3] = [
        TypographyWeight::Normal,
        TypographyWeight::Balanced,
        TypographyWeight::Intense,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            TypographyWeight::Normal => "normal",
            TypographyWeight::Balanced => "balanced",
            TypographyWeight::Intense => "intense",
        }
    }

    pub fn from_name(value: &str) -> Option<TypographyWeight> {
        TypographyWeight::ALL
            .into_iter()
            .find(|weight| weight.as_str() == value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypographyWeightOption {
    pub id: &'static str,
    pub label: &'static str,
    pub value: u16,
}

pub const TYPOGRAPHY_WEIGHTS: &[TypographyWeightOption] = &[
    TypographyWeightOption {
        id: "normal",
        label: "Normal",
        value: 400,
    },
    TypographyWeightOption {
        id: "balanced",
        label: "Equilibrado",
        value: 450,
    },
    TypographyWeightOption {
        id: "intense",
        label: "Intenso",
        value: 500,
    },
];

pub fn weight_option(weight: TypographyWeight) -> &'static TypographyWeightOption {
    TYPOGRAPHY_WEIGHTS
        .iter()
        .find(|item| item.id == weight.as_str())
        .unwrap_or(&TYPOGRAPHY_WEIGHTS[0])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypographySettings {
    pub ui_font: &'static str,
    pub code_font: &'static str,
    /// Escala de la interfaz en porcentaje (100 = tamaño actual).
    pub ui_scale: i32,
    /// Escala extra del chat en porcentaje.
    pub chat_scale: i32,
    pub ui_weight: TypographyWeight,
    /// Tamaño del terminal en píxeles.
    pub terminal_size: i32,
    /// Tamaño de bloques de código y diffs en píxeles.
    pub code_size: i32,
}

impl Default for TypographySettings {
    fn default() -> Self {
        DEFAULT_TYPOGRAPHY
    }
}

pub const DEFAULT_TYPOGRAPHY: TypographySettings = TypographySettings {
    ui_font: "inter",
    code_font: "system",
    ui_scale: 100,
    chat_scale: 100,
    ui_weight: TypographyWeight::Normal,
    terminal_size: 12,
    code_size: 12,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumericLimit {
    pub min: i32,
    pub max: i32,
    pub step: i32,
}

pub struct TypographyLimits {
    pub ui_scale: NumericLimit,
    pub chat_scale: NumericLimit,
    pub terminal_size: NumericLimit,
    pub code_size: NumericLimit,
}

pub const TYPOGRAPHY_LIMITS: TypographyLimits = TypographyLimits {
    ui_scale: NumericLimit {
        min: 85,
        max: 130,
        step: 5,
    },
    chat_scale: NumericLimit {
        min: 85,
        max: 130,
        step: 5,
    },
    terminal_size: NumericLimit {
        min: 10,
        max: 24,
        step: 1,
    },
    code_size: NumericLimit {
        min: 10,
        max: 20,
        step: 1,
    },
};

fn clamp(value: f64, min: i32, max: i32) -> i32 {
    (max as f64).min((min as f64).max(value.round())) as i32
}

fn font_by_id(
    options: &'static [FontOption],
    id: Option<&str>,
    fallback: &'static str,
) -> &'static FontOption {
    options
        .iter()
        .find(|option| Some(option.id) == id)
        .or_else(|| options.iter().find(|option| option.id == fallback))
        .unwrap_or(&options[0])
}

fn number(value: Option<&Value>, limits: NumericLimit, fallback: i32) -> i32 {
    match value.and_then(Value::as_f64) {
        Some(value) if value.is_finite() => clamp(value, limits.min, limits.max),
        _ => fallback,
    }
}

/// Resuelve el JSON guardado, ignorando campos ausentes o inválidos.
pub fn resolve_typography(raw: Option<&str>) -> TypographySettings {
    let parsed: Value = raw
        .filter(|raw| !raw.is_empty())
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or(Value::Null);
    let field = |name: &str| parsed.get(name);

    let ui_font = font_by_id(
        UI_FONTS,
        field("uiFont").and_then(Value::as_str),
        DEFAULT_TYPOGRAPHY.ui_font,
    )
    .id;
    let code_font = font_by_id(
        CODE_FONTS,
        field("codeFont").and_then(Value::as_str),
        DEFAULT_TYPOGRAPHY.code_font,
    )
    .id;
    let ui_weight = field("uiWeight")
        .and_then(Value::as_str)
        .and_then(TypographyWeight::from_name)
        .unwrap_or(DEFAULT_TYPOGRAPHY.ui_weight);

    TypographySettings {
        ui_font,
        code_font,
        ui_scale: number(
            field("uiScale"),
            TYPOGRAPHY_LIMITS.ui_scale,
            DEFAULT_TYPOGRAPHY.ui_scale,
        ),
        chat_scale: number(
            field("chatScale"),
            TYPOGRAPHY_LIMITS.chat_scale,
            DEFAULT_TYPOGRAPHY.chat_scale,
        ),
        ui_weight,
        terminal_size: number(
            field("terminalSize"),
            TYPOGRAPHY_LIMITS.terminal_size,
            DEFAULT_TYPOGRAPHY.terminal_size,
        ),
        code_size: number(
            field("codeSize"),
            TYPOGRAPHY_LIMITS.code_size,
            DEFAULT_TYPOGRAPHY.code_size,
        ),
    }
}

/// Custom properties que aplica la capa de presentación.
pub fn typography_style(settings: &TypographySettings) -> BTreeMap<String, String> {
    let ui_font = font_by_id(UI_FONTS, Some(settings.ui_font), DEFAULT_TYPOGRAPHY.ui_font);
    let code_font = font_by_id(
        CODE_FONTS,
        Some(settings.code_font),
        DEFAULT_TYPOGRAPHY.code_font,
    );
    let weight = TYPOGRAPHY_WEIGHTS
        .iter()
        .find(|item| item.id == settings.ui_weight.as_str())
        .unwrap_or(&TYPOGRAPHY_WEIGHTS[0]);
    BTreeMap::from([
        ("--font-ui".to_string(), ui_font.stack.to_string()),
        ("--font-code".to_string(), code_font.stack.to_string()),
        (
            "--ui-font-scale".to_string(),
            format_scale(settings.ui_scale),
        ),
        (
            "--chat-font-scale".to_string(),
            format_scale(settings.chat_scale),
        ),
        ("--ui-font-weight".to_string(), weight.value.to_string()),
        (
            "--terminal-font-size".to_string(),
            format!("{}px", settings.terminal_size),
        ),
        (
            "--code-font-size".to_string(),
            format!("{}px", settings.code_size),
        ),
    ])
}

fn format_scale(percent: i32) -> String {
    format!("{}", percent as f64 / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_broken_json_uses_defaults() {
        assert_eq!(resolve_typography(None), DEFAULT_TYPOGRAPHY);
        assert_eq!(resolve_typography(Some("{no es json")), DEFAULT_TYPOGRAPHY);
        assert_eq!(resolve_typography(Some("\"texto\"")), DEFAULT_TYPOGRAPHY);
        assert_eq!(
            resolve_typography(Some(r#"{"uiFont":"no-existe"}"#)),
            DEFAULT_TYPOGRAPHY
        );
    }

    #[test]
    fn limits_scales_and_sizes_and_discards_invalid_values() {
        let settings = resolve_typography(Some(
            r#"{
                "uiScale": 999,
                "chatScale": 10,
                "terminalSize": 200,
                "codeSize": -4,
                "uiWeight": "inventado",
                "codeFont": 123
            }"#,
        ));

        assert_eq!(settings.ui_scale, TYPOGRAPHY_LIMITS.ui_scale.max);
        assert_eq!(settings.chat_scale, TYPOGRAPHY_LIMITS.chat_scale.min);
        assert_eq!(settings.terminal_size, TYPOGRAPHY_LIMITS.terminal_size.max);
        assert_eq!(settings.code_size, TYPOGRAPHY_LIMITS.code_size.min);
        assert_eq!(settings.ui_weight, DEFAULT_TYPOGRAPHY.ui_weight);
        assert_eq!(settings.code_font, DEFAULT_TYPOGRAPHY.code_font);
    }

    #[test]
    fn resolves_known_fonts_and_weight() {
        let settings = resolve_typography(Some(
            r#"{
                "uiFont": "roboto",
                "codeFont": "fira",
                "uiWeight": "intense"
            }"#,
        ));
        assert_eq!(settings.ui_font, "roboto");
        assert_eq!(settings.code_font, "fira");
        assert_eq!(settings.ui_weight, TypographyWeight::Intense);
    }

    #[test]
    fn produces_css_custom_properties() {
        let style = typography_style(&TypographySettings {
            code_font: CODE_FONTS[1].id,
            ui_scale: 115,
            chat_scale: 125,
            ui_weight: TypographyWeight::Intense,
            terminal_size: 18,
            code_size: 14,
            ..DEFAULT_TYPOGRAPHY
        });

        assert!(style["--font-ui"].contains("Inter"));
        assert!(style["--font-code"].contains("Fira Code"));
        assert_eq!(style["--ui-font-scale"], "1.15");
        assert_eq!(style["--chat-font-scale"], "1.25");
        assert_eq!(style["--ui-font-weight"], "500");
        assert_eq!(style["--terminal-font-size"], "18px");
        assert_eq!(style["--code-font-size"], "14px");
    }

    #[test]
    fn scale_100_formats_as_integer() {
        let style = typography_style(&DEFAULT_TYPOGRAPHY);
        assert_eq!(style["--ui-font-scale"], "1");
        assert_eq!(style["--chat-font-scale"], "1");
    }

    #[test]
    fn unknown_font_falls_back_to_default() {
        let style = typography_style(&TypographySettings {
            ui_font: "no-existe",
            code_font: "no-existe",
            ..DEFAULT_TYPOGRAPHY
        });
        assert!(style["--font-ui"].starts_with("\"Inter\""));
        assert!(style["--font-code"].starts_with("ui-monospace"));
    }
}
