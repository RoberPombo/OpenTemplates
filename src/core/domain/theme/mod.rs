//! Tema y tipografía, portados desde `OpenConfApp/src/domain/theme`.

pub mod themes;
pub mod typography;

pub use themes::{
    ACCENT_DEFS, AccentDef, AccentId, DEFAULT_ACCENT, DEFAULT_THEME, THEME_DEFS, ThemeDef, ThemeId,
    ThemeSelection, ThemeToken, ThemeTokens, accent_def, contrast_ratio, resolve_theme_selection,
    theme_def, theme_style, theme_tokens, theme_variable,
};
pub use typography::{
    CODE_FONTS, DEFAULT_TYPOGRAPHY, FontOption, NumericLimit, TYPOGRAPHY_LIMITS,
    TYPOGRAPHY_WEIGHTS, TypographyLimits, TypographySettings, TypographyWeight,
    TypographyWeightOption, UI_FONTS, resolve_typography, typography_style, weight_option,
};
