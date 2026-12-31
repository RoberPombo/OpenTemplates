//! Tokens semánticos de tema y acentos, portados de
//! `OpenConfApp/src/domain/theme/themes.ts`.
//!
//! La app no guarda colores en CSS: [`theme_style`] produce las custom
//! properties que se aplican en el arranque y al cambiar de tema. Todos los
//! temas declaran exactamente el mismo conjunto de tokens, y los acentos solo
//! sobrescriben los tokens de acento, así que ningún token puede quedar sin
//! valor.

use std::collections::BTreeMap;

/// Nombres de token en el mismo orden que el original TS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThemeToken {
    Bg,
    BgDeep,
    Surface,
    Surface2,
    Surface3,
    Surface4,
    SurfaceHover,
    SurfaceActive,
    Field,
    SidebarFrom,
    SidebarTo,
    Line,
    LineSoft,
    LineStrong,
    LineHover,
    Text,
    TextStrong,
    TextSoft,
    Muted,
    Muted2,
    Faint,
    Accent,
    AccentStrong,
    AccentDeep,
    AccentDim,
    AccentSoft,
    AccentBorder,
    AccentText,
    AccentTextStrong,
    SuccessTextStrong,
    OnAccent,
    OnAccentStrong,
    Danger,
    DangerText,
    DangerTextStrong,
    DangerBorder,
    Warning,
    WarningText,
    WarningTextStrong,
    WarningSoft,
    WarningBorder,
    WarningWarmText,
    Info,
    InfoText,
    InfoTextStrong,
    InfoBorder,
    Track,
    ShadowColor,
    Overlay,
}

impl ThemeToken {
    /// Todos los tokens que declara cualquier tema.
    pub const ALL: [ThemeToken; 49] = [
        ThemeToken::Bg,
        ThemeToken::BgDeep,
        ThemeToken::Surface,
        ThemeToken::Surface2,
        ThemeToken::Surface3,
        ThemeToken::Surface4,
        ThemeToken::SurfaceHover,
        ThemeToken::SurfaceActive,
        ThemeToken::Field,
        ThemeToken::SidebarFrom,
        ThemeToken::SidebarTo,
        ThemeToken::Line,
        ThemeToken::LineSoft,
        ThemeToken::LineStrong,
        ThemeToken::LineHover,
        ThemeToken::Text,
        ThemeToken::TextStrong,
        ThemeToken::TextSoft,
        ThemeToken::Muted,
        ThemeToken::Muted2,
        ThemeToken::Faint,
        ThemeToken::Accent,
        ThemeToken::AccentStrong,
        ThemeToken::AccentDeep,
        ThemeToken::AccentDim,
        ThemeToken::AccentSoft,
        ThemeToken::AccentBorder,
        ThemeToken::AccentText,
        ThemeToken::AccentTextStrong,
        ThemeToken::SuccessTextStrong,
        ThemeToken::OnAccent,
        ThemeToken::OnAccentStrong,
        ThemeToken::Danger,
        ThemeToken::DangerText,
        ThemeToken::DangerTextStrong,
        ThemeToken::DangerBorder,
        ThemeToken::Warning,
        ThemeToken::WarningText,
        ThemeToken::WarningTextStrong,
        ThemeToken::WarningSoft,
        ThemeToken::WarningBorder,
        ThemeToken::WarningWarmText,
        ThemeToken::Info,
        ThemeToken::InfoText,
        ThemeToken::InfoTextStrong,
        ThemeToken::InfoBorder,
        ThemeToken::Track,
        ThemeToken::ShadowColor,
        ThemeToken::Overlay,
    ];

    /// Nombre original del token (`surface2`, `onAccentStrong`…).
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeToken::Bg => "bg",
            ThemeToken::BgDeep => "bgDeep",
            ThemeToken::Surface => "surface",
            ThemeToken::Surface2 => "surface2",
            ThemeToken::Surface3 => "surface3",
            ThemeToken::Surface4 => "surface4",
            ThemeToken::SurfaceHover => "surfaceHover",
            ThemeToken::SurfaceActive => "surfaceActive",
            ThemeToken::Field => "field",
            ThemeToken::SidebarFrom => "sidebarFrom",
            ThemeToken::SidebarTo => "sidebarTo",
            ThemeToken::Line => "line",
            ThemeToken::LineSoft => "lineSoft",
            ThemeToken::LineStrong => "lineStrong",
            ThemeToken::LineHover => "lineHover",
            ThemeToken::Text => "text",
            ThemeToken::TextStrong => "textStrong",
            ThemeToken::TextSoft => "textSoft",
            ThemeToken::Muted => "muted",
            ThemeToken::Muted2 => "muted2",
            ThemeToken::Faint => "faint",
            ThemeToken::Accent => "accent",
            ThemeToken::AccentStrong => "accentStrong",
            ThemeToken::AccentDeep => "accentDeep",
            ThemeToken::AccentDim => "accentDim",
            ThemeToken::AccentSoft => "accentSoft",
            ThemeToken::AccentBorder => "accentBorder",
            ThemeToken::AccentText => "accentText",
            ThemeToken::AccentTextStrong => "accentTextStrong",
            ThemeToken::SuccessTextStrong => "successTextStrong",
            ThemeToken::OnAccent => "onAccent",
            ThemeToken::OnAccentStrong => "onAccentStrong",
            ThemeToken::Danger => "danger",
            ThemeToken::DangerText => "dangerText",
            ThemeToken::DangerTextStrong => "dangerTextStrong",
            ThemeToken::DangerBorder => "dangerBorder",
            ThemeToken::Warning => "warning",
            ThemeToken::WarningText => "warningText",
            ThemeToken::WarningTextStrong => "warningTextStrong",
            ThemeToken::WarningSoft => "warningSoft",
            ThemeToken::WarningBorder => "warningBorder",
            ThemeToken::WarningWarmText => "warningWarmText",
            ThemeToken::Info => "info",
            ThemeToken::InfoText => "infoText",
            ThemeToken::InfoTextStrong => "infoTextStrong",
            ThemeToken::InfoBorder => "infoBorder",
            ThemeToken::Track => "track",
            ThemeToken::ShadowColor => "shadowColor",
            ThemeToken::Overlay => "overlay",
        }
    }

    /// Busca un token por su nombre original.
    pub fn from_name(name: &str) -> Option<ThemeToken> {
        ThemeToken::ALL
            .into_iter()
            .find(|token| token.as_str() == name)
    }
}

/// Conjunto completo de tokens de un tema, con el acento ya aplicado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeTokens {
    values: BTreeMap<ThemeToken, &'static str>,
}

impl ThemeTokens {
    /// Valor de un token, siempre presente.
    pub fn get(&self, token: ThemeToken) -> &'static str {
        self.values[&token]
    }

    /// Valor de un token por su nombre original.
    pub fn get_name(&self, name: &str) -> Option<&'static str> {
        ThemeToken::from_name(name).map(|token| self.get(token))
    }

    /// Todos los tokens en orden canónico.
    pub fn iter(&self) -> impl Iterator<Item = (ThemeToken, &'static str)> + '_ {
        self.values.iter().map(|(token, value)| (*token, *value))
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// Tema de color disponible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThemeId {
    Dark,
    Light,
    Pitch,
}

impl ThemeId {
    pub const ALL: [ThemeId; 3] = [ThemeId::Dark, ThemeId::Light, ThemeId::Pitch];

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeId::Dark => "dark",
            ThemeId::Light => "light",
            ThemeId::Pitch => "pitch",
        }
    }

    pub fn from_name(value: &str) -> Option<ThemeId> {
        ThemeId::ALL.into_iter().find(|id| id.as_str() == value)
    }
}

/// Acento de color disponible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccentId {
    Verde,
    Azul,
    Violeta,
}

impl AccentId {
    pub const ALL: [AccentId; 3] = [AccentId::Verde, AccentId::Azul, AccentId::Violeta];

    pub fn as_str(self) -> &'static str {
        match self {
            AccentId::Verde => "verde",
            AccentId::Azul => "azul",
            AccentId::Violeta => "violeta",
        }
    }

    pub fn from_name(value: &str) -> Option<AccentId> {
        AccentId::ALL.into_iter().find(|id| id.as_str() == value)
    }
}

/// Selección persistida de tema y acento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeSelection {
    pub theme: ThemeId,
    pub accent: AccentId,
}

pub const DEFAULT_THEME: ThemeId = ThemeId::Dark;
pub const DEFAULT_ACCENT: AccentId = AccentId::Verde;

/// Definición base de un tema.
pub struct ThemeDef {
    pub label: &'static str,
    pub tokens: &'static [(ThemeToken, &'static str)],
}

const DARK_TOKENS: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Bg, "#0b0e12"),
    (ThemeToken::BgDeep, "#0a0f14"),
    (ThemeToken::Surface, "#11161c"),
    (ThemeToken::Surface2, "#161c24"),
    (ThemeToken::Surface3, "#1a222c"),
    (ThemeToken::Surface4, "#1d2630"),
    (ThemeToken::SurfaceHover, "#151b22"),
    (ThemeToken::SurfaceActive, "#1a2530"),
    (ThemeToken::Field, "#0f141a"),
    (ThemeToken::SidebarFrom, "#121820"),
    (ThemeToken::SidebarTo, "#0e1218"),
    (ThemeToken::Line, "#232b35"),
    (ThemeToken::LineSoft, "#1a222b"),
    (ThemeToken::LineStrong, "#2a3541"),
    (ThemeToken::LineHover, "#34434f"),
    (ThemeToken::Text, "#e7edf4"),
    (ThemeToken::TextStrong, "#eaf1f8"),
    (ThemeToken::TextSoft, "#c7d4e2"),
    (ThemeToken::Muted, "#8b97a6"),
    (ThemeToken::Muted2, "#74808e"),
    (ThemeToken::Faint, "#586574"),
    (ThemeToken::Accent, "#3ddc97"),
    (ThemeToken::AccentStrong, "#62f0b4"),
    (ThemeToken::AccentDeep, "#2bbf83"),
    (ThemeToken::AccentDim, "#1f6f52"),
    (ThemeToken::AccentSoft, "#18261f"),
    (ThemeToken::AccentBorder, "#2c3f35"),
    (ThemeToken::AccentText, "#a7f3c8"),
    (ThemeToken::AccentTextStrong, "#b9f5ce"),
    (ThemeToken::SuccessTextStrong, "#b9f5ce"),
    (ThemeToken::OnAccent, "#07120d"),
    (ThemeToken::OnAccentStrong, "#04110b"),
    (ThemeToken::Danger, "#ff6b6b"),
    (ThemeToken::DangerText, "#ffb1b1"),
    (ThemeToken::DangerTextStrong, "#ffd3d3"),
    (ThemeToken::DangerBorder, "#4a2626"),
    (ThemeToken::Warning, "#f5c451"),
    (ThemeToken::WarningText, "#f2d894"),
    (ThemeToken::WarningTextStrong, "#ffc45c"),
    (ThemeToken::WarningSoft, "#1c1710"),
    (ThemeToken::WarningBorder, "#4a3a1d"),
    (ThemeToken::WarningWarmText, "#ffb98a"),
    (ThemeToken::Info, "#7aa2ff"),
    (ThemeToken::InfoText, "#a9c2ff"),
    (ThemeToken::InfoTextStrong, "#8ec5ff"),
    (ThemeToken::InfoBorder, "#274057"),
    (ThemeToken::Track, "#2b3743"),
    (ThemeToken::ShadowColor, "#000000"),
    (ThemeToken::Overlay, "rgba(3, 6, 9, 0.7)"),
];

const LIGHT_TOKENS: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Bg, "#f4f6f9"),
    (ThemeToken::BgDeep, "#edf1f6"),
    (ThemeToken::Surface, "#ffffff"),
    (ThemeToken::Surface2, "#f7f9fc"),
    (ThemeToken::Surface3, "#eef2f7"),
    (ThemeToken::Surface4, "#e8edf4"),
    (ThemeToken::SurfaceHover, "#f0f4f9"),
    (ThemeToken::SurfaceActive, "#e6eef7"),
    (ThemeToken::Field, "#ffffff"),
    (ThemeToken::SidebarFrom, "#ffffff"),
    (ThemeToken::SidebarTo, "#f2f6fa"),
    (ThemeToken::Line, "#d8e0e9"),
    (ThemeToken::LineSoft, "#e6ebf1"),
    (ThemeToken::LineStrong, "#c4d0dc"),
    (ThemeToken::LineHover, "#9aaaba"),
    (ThemeToken::Text, "#16202b"),
    (ThemeToken::TextStrong, "#0c141c"),
    (ThemeToken::TextSoft, "#33414f"),
    (ThemeToken::Muted, "#586777"),
    (ThemeToken::Muted2, "#657483"),
    (ThemeToken::Faint, "#7c8a98"),
    (ThemeToken::Accent, "#0f7a55"),
    (ThemeToken::AccentStrong, "#0b6345"),
    (ThemeToken::AccentDeep, "#0d6b4a"),
    (ThemeToken::AccentDim, "#3d8f72"),
    (ThemeToken::AccentSoft, "#e5f5ee"),
    (ThemeToken::AccentBorder, "#a7d9c5"),
    (ThemeToken::AccentText, "#0d6b4a"),
    (ThemeToken::AccentTextStrong, "#07543a"),
    (ThemeToken::SuccessTextStrong, "#07543a"),
    (ThemeToken::OnAccent, "#ffffff"),
    (ThemeToken::OnAccentStrong, "#ffffff"),
    (ThemeToken::Danger, "#b42318"),
    (ThemeToken::DangerText, "#a61b14"),
    (ThemeToken::DangerTextStrong, "#8f1710"),
    (ThemeToken::DangerBorder, "#e7b4b0"),
    (ThemeToken::Warning, "#8a5a00"),
    (ThemeToken::WarningText, "#7a5200"),
    (ThemeToken::WarningTextStrong, "#6b4700"),
    (ThemeToken::WarningSoft, "#fff6df"),
    (ThemeToken::WarningBorder, "#e8cf96"),
    (ThemeToken::WarningWarmText, "#9a4b00"),
    (ThemeToken::Info, "#1d5bbf"),
    (ThemeToken::InfoText, "#1a4fa5"),
    (ThemeToken::InfoTextStrong, "#14408a"),
    (ThemeToken::InfoBorder, "#b8cdf0"),
    (ThemeToken::Track, "#d5dee8"),
    (ThemeToken::ShadowColor, "#1a2430"),
    (ThemeToken::Overlay, "rgba(20, 28, 38, 0.42)"),
];

const PITCH_TOKENS: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Bg, "#000000"),
    (ThemeToken::BgDeep, "#000000"),
    (ThemeToken::Surface, "#050505"),
    (ThemeToken::Surface2, "#0a0a0a"),
    (ThemeToken::Surface3, "#111111"),
    (ThemeToken::Surface4, "#171717"),
    (ThemeToken::SurfaceHover, "#0d0d0d"),
    (ThemeToken::SurfaceActive, "#161616"),
    (ThemeToken::Field, "#060606"),
    (ThemeToken::SidebarFrom, "#060606"),
    (ThemeToken::SidebarTo, "#000000"),
    (ThemeToken::Line, "#1f1f1f"),
    (ThemeToken::LineSoft, "#141414"),
    (ThemeToken::LineStrong, "#2b2b2b"),
    (ThemeToken::LineHover, "#3d3d3d"),
    (ThemeToken::Text, "#d4d4d4"),
    (ThemeToken::TextStrong, "#ffffff"),
    (ThemeToken::TextSoft, "#bdbdbd"),
    (ThemeToken::Muted, "#9c9c9c"),
    (ThemeToken::Muted2, "#8a8a8a"),
    (ThemeToken::Faint, "#6b6b6b"),
    (ThemeToken::Accent, "#3794ff"),
    (ThemeToken::AccentStrong, "#6cb2ff"),
    (ThemeToken::AccentDeep, "#1f74d1"),
    (ThemeToken::AccentDim, "#17456e"),
    (ThemeToken::AccentSoft, "#071421"),
    (ThemeToken::AccentBorder, "#1e3a55"),
    (ThemeToken::AccentText, "#9dc7ff"),
    (ThemeToken::AccentTextStrong, "#c3ddff"),
    (ThemeToken::SuccessTextStrong, "#9ff0c4"),
    (ThemeToken::OnAccent, "#000000"),
    (ThemeToken::OnAccentStrong, "#000000"),
    (ThemeToken::Danger, "#f87171"),
    (ThemeToken::DangerText, "#ffb1b1"),
    (ThemeToken::DangerTextStrong, "#ffd3d3"),
    (ThemeToken::DangerBorder, "#4a2020"),
    (ThemeToken::Warning, "#fecc00"),
    (ThemeToken::WarningText, "#ffdf70"),
    (ThemeToken::WarningTextStrong, "#ffe680"),
    (ThemeToken::WarningSoft, "#171200"),
    (ThemeToken::WarningBorder, "#4a3c0d"),
    (ThemeToken::WarningWarmText, "#ffb98a"),
    (ThemeToken::Info, "#56b6ff"),
    (ThemeToken::InfoText, "#a9c2ff"),
    (ThemeToken::InfoTextStrong, "#8ec5ff"),
    (ThemeToken::InfoBorder, "#1e3a55"),
    (ThemeToken::Track, "#262626"),
    (ThemeToken::ShadowColor, "#000000"),
    (ThemeToken::Overlay, "rgba(0, 0, 0, 0.72)"),
];

pub static THEME_DEFS: [ThemeDef; 3] = [
    ThemeDef {
        label: "Oscuro",
        tokens: DARK_TOKENS,
    },
    ThemeDef {
        label: "Claro",
        tokens: LIGHT_TOKENS,
    },
    ThemeDef {
        label: "Pitch Black",
        tokens: PITCH_TOKENS,
    },
];

/// Definición base de un tema.
pub fn theme_def(theme: ThemeId) -> &'static ThemeDef {
    match theme {
        ThemeId::Dark => &THEME_DEFS[0],
        ThemeId::Light => &THEME_DEFS[1],
        ThemeId::Pitch => &THEME_DEFS[2],
    }
}

/// Sobrescrituras de un acento sobre los tokens base de cada tema.
pub struct AccentDef {
    pub label: &'static str,
    pub dark: &'static [(ThemeToken, &'static str)],
    pub light: &'static [(ThemeToken, &'static str)],
    pub pitch: &'static [(ThemeToken, &'static str)],
}

impl AccentDef {
    pub fn overrides(&self, theme: ThemeId) -> &'static [(ThemeToken, &'static str)] {
        match theme {
            ThemeId::Dark => self.dark,
            ThemeId::Light => self.light,
            ThemeId::Pitch => self.pitch,
        }
    }
}

const VERDE_DARK_OVERRIDES: &[(ThemeToken, &'static str)] = &[];

const VERDE_LIGHT_OVERRIDES: &[(ThemeToken, &'static str)] = &[];

const VERDE_PITCH_OVERRIDES: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Accent, "#4ade80"),
    (ThemeToken::AccentStrong, "#86efac"),
    (ThemeToken::AccentDeep, "#22c55e"),
    (ThemeToken::AccentDim, "#14532d"),
    (ThemeToken::AccentSoft, "#06140c"),
    (ThemeToken::AccentBorder, "#1c3b28"),
    (ThemeToken::AccentText, "#a7f3c8"),
    (ThemeToken::AccentTextStrong, "#c9f9dd"),
    (ThemeToken::SuccessTextStrong, "#c9f9dd"),
    (ThemeToken::OnAccent, "#000000"),
    (ThemeToken::OnAccentStrong, "#000000"),
];

const AZUL_DARK_OVERRIDES: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Accent, "#5aa0ff"),
    (ThemeToken::AccentStrong, "#8ec5ff"),
    (ThemeToken::AccentDeep, "#3f82e0"),
    (ThemeToken::AccentDim, "#24507f"),
    (ThemeToken::AccentSoft, "#101a2a"),
    (ThemeToken::AccentBorder, "#274057"),
    (ThemeToken::AccentText, "#a9c2ff"),
    (ThemeToken::AccentTextStrong, "#cfe2ff"),
    (ThemeToken::SuccessTextStrong, "#cfe2ff"),
    (ThemeToken::OnAccent, "#04101f"),
    (ThemeToken::OnAccentStrong, "#02101f"),
];

const AZUL_LIGHT_OVERRIDES: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Accent, "#1d5bbf"),
    (ThemeToken::AccentStrong, "#164a9e"),
    (ThemeToken::AccentDeep, "#1a54b0"),
    (ThemeToken::AccentDim, "#4f82c4"),
    (ThemeToken::AccentSoft, "#e8f0fd"),
    (ThemeToken::AccentBorder, "#b8cdf0"),
    (ThemeToken::AccentText, "#17458f"),
    (ThemeToken::AccentTextStrong, "#0f3572"),
    (ThemeToken::SuccessTextStrong, "#0f3572"),
    (ThemeToken::OnAccent, "#ffffff"),
    (ThemeToken::OnAccentStrong, "#ffffff"),
];

const AZUL_PITCH_OVERRIDES: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Accent, "#3794ff"),
    (ThemeToken::AccentStrong, "#6cb2ff"),
    (ThemeToken::AccentDeep, "#1f74d1"),
    (ThemeToken::AccentDim, "#17456e"),
    (ThemeToken::AccentSoft, "#071421"),
    (ThemeToken::AccentBorder, "#1e3a55"),
    (ThemeToken::AccentText, "#9dc7ff"),
    (ThemeToken::AccentTextStrong, "#c3ddff"),
    (ThemeToken::SuccessTextStrong, "#c3ddff"),
    (ThemeToken::OnAccent, "#000000"),
    (ThemeToken::OnAccentStrong, "#000000"),
];

const VIOLETA_DARK_OVERRIDES: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Accent, "#b18cff"),
    (ThemeToken::AccentStrong, "#cdb4ff"),
    (ThemeToken::AccentDeep, "#8e68e0"),
    (ThemeToken::AccentDim, "#4c3775"),
    (ThemeToken::AccentSoft, "#1a1426"),
    (ThemeToken::AccentBorder, "#352a4d"),
    (ThemeToken::AccentText, "#d6c4ff"),
    (ThemeToken::AccentTextStrong, "#e7dcff"),
    (ThemeToken::SuccessTextStrong, "#e7dcff"),
    (ThemeToken::OnAccent, "#130a24"),
    (ThemeToken::OnAccentStrong, "#0d0619"),
];

const VIOLETA_LIGHT_OVERRIDES: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Accent, "#6b3fc4"),
    (ThemeToken::AccentStrong, "#5530a3"),
    (ThemeToken::AccentDeep, "#6039b3"),
    (ThemeToken::AccentDim, "#8a6cc0"),
    (ThemeToken::AccentSoft, "#f1ecfb"),
    (ThemeToken::AccentBorder, "#d5c6ee"),
    (ThemeToken::AccentText, "#56329f"),
    (ThemeToken::AccentTextStrong, "#44257f"),
    (ThemeToken::SuccessTextStrong, "#44257f"),
    (ThemeToken::OnAccent, "#ffffff"),
    (ThemeToken::OnAccentStrong, "#ffffff"),
];

const VIOLETA_PITCH_OVERRIDES: &[(ThemeToken, &'static str)] = &[
    (ThemeToken::Accent, "#b18cff"),
    (ThemeToken::AccentStrong, "#cdb4ff"),
    (ThemeToken::AccentDeep, "#8e68e0"),
    (ThemeToken::AccentDim, "#4a3370"),
    (ThemeToken::AccentSoft, "#120c1f"),
    (ThemeToken::AccentBorder, "#33254d"),
    (ThemeToken::AccentText, "#d6c4ff"),
    (ThemeToken::AccentTextStrong, "#e7dcff"),
    (ThemeToken::SuccessTextStrong, "#e7dcff"),
    (ThemeToken::OnAccent, "#000000"),
    (ThemeToken::OnAccentStrong, "#000000"),
];

pub static ACCENT_DEFS: [AccentDef; 3] = [
    AccentDef {
        label: "Verde",
        dark: VERDE_DARK_OVERRIDES,
        light: VERDE_LIGHT_OVERRIDES,
        pitch: VERDE_PITCH_OVERRIDES,
    },
    AccentDef {
        label: "Azul",
        dark: AZUL_DARK_OVERRIDES,
        light: AZUL_LIGHT_OVERRIDES,
        pitch: AZUL_PITCH_OVERRIDES,
    },
    AccentDef {
        label: "Violeta",
        dark: VIOLETA_DARK_OVERRIDES,
        light: VIOLETA_LIGHT_OVERRIDES,
        pitch: VIOLETA_PITCH_OVERRIDES,
    },
];

/// Definición de un acento y sus sobrescrituras.
pub fn accent_def(accent: AccentId) -> &'static AccentDef {
    match accent {
        AccentId::Verde => &ACCENT_DEFS[0],
        AccentId::Azul => &ACCENT_DEFS[1],
        AccentId::Violeta => &ACCENT_DEFS[2],
    }
}

/// Resuelve una selección tolerando valores viejos o corruptos.
pub fn resolve_theme_selection(theme: Option<&str>, accent: Option<&str>) -> ThemeSelection {
    ThemeSelection {
        theme: theme.and_then(ThemeId::from_name).unwrap_or(DEFAULT_THEME),
        accent: accent
            .and_then(AccentId::from_name)
            .unwrap_or(DEFAULT_ACCENT),
    }
}

/// Tokens completos del tema con el acento aplicado.
pub fn theme_tokens(theme: ThemeId, accent: AccentId) -> ThemeTokens {
    let mut values: BTreeMap<ThemeToken, &'static str> =
        theme_def(theme).tokens.iter().copied().collect();
    for (token, value) in accent_def(accent).overrides(theme) {
        values.insert(*token, *value);
    }
    ThemeTokens { values }
}

/// Nombre de custom property para un token (`surface2` → `--surface-2`).
pub fn theme_variable(token: ThemeToken) -> String {
    let mut out = String::from("--");
    for ch in token.as_str().chars() {
        if ch.is_ascii_uppercase() {
            out.push('-');
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_ascii_digit() {
            out.push('-');
            out.push(ch);
        } else {
            out.push(ch);
        }
    }
    out
}

/// Custom properties listas para aplicar al estilo.
pub fn theme_style(theme: ThemeId, accent: AccentId) -> BTreeMap<String, String> {
    let tokens = theme_tokens(theme, accent);
    ThemeToken::ALL
        .into_iter()
        .map(|name| (theme_variable(name), tokens.get(name).to_string()))
        .collect()
}

fn channel(value: f64) -> f64 {
    let normalized = value / 255.0;
    if normalized <= 0.03928 {
        normalized / 12.92
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4)
    }
}

fn parse_hex(color: &str) -> Option<[f64; 3]> {
    let value = color.trim().strip_prefix('#').unwrap_or(color.trim());
    let parse = |part: &str| u8::from_str_radix(part, 16).ok().map(f64::from);
    if value.len() == 3 {
        let mut iter = value.chars();
        let channel = |ch: char| {
            let mut s = String::new();
            s.push(ch);
            s.push(ch);
            u8::from_str_radix(&s, 16).ok().map(f64::from)
        };
        Some([
            channel(iter.next()?)?,
            channel(iter.next()?)?,
            channel(iter.next()?)?,
        ])
    } else if value.len() == 6 {
        Some([
            parse(&value[0..2])?,
            parse(&value[2..4])?,
            parse(&value[4..6])?,
        ])
    } else {
        None
    }
}

/// Contraste WCAG entre dos colores hex; `None` si alguno no es hex.
pub fn contrast_ratio(foreground: &str, background: &str) -> Option<f64> {
    let fg = parse_hex(foreground)?;
    let bg = parse_hex(background)?;
    let luminance = |rgb: [f64; 3]| {
        0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
    };
    let a = luminance(fg);
    let b = luminance(bg);
    let lighter = a.max(b);
    let darker = a.min(b);
    Some((lighter + 0.05) / (darker + 0.05))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_color(value: &str) -> bool {
        if let Some(hex) = value.strip_prefix('#') {
            hex.len() == 6 && hex.chars().all(|ch| ch.is_ascii_hexdigit())
        } else {
            value.starts_with("rgba(")
        }
    }

    fn ratio(a: &str, b: &str) -> f64 {
        contrast_ratio(a, b).unwrap_or_else(|| panic!("Color no hexadecimal: {a} / {b}"))
    }

    #[test]
    fn each_theme_declares_exactly_all_tokens() {
        for id in ThemeId::ALL {
            let def = theme_def(id);
            let mut keys: Vec<&str> = def.tokens.iter().map(|(token, _)| token.as_str()).collect();
            let mut expected: Vec<&str> =
                ThemeToken::ALL.iter().map(|token| token.as_str()).collect();
            keys.sort_unstable();
            expected.sort_unstable();
            assert_eq!(keys, expected, "tema {}", id.as_str());
            for (token, value) in def.tokens {
                assert!(
                    is_color(value),
                    "{} / {} = {}",
                    id.as_str(),
                    token.as_str(),
                    value
                );
            }
        }
    }

    #[test]
    fn each_accent_defines_full_token_set_in_all_themes() {
        for accent_id in AccentId::ALL {
            for theme_id in ThemeId::ALL {
                let tokens = theme_tokens(theme_id, accent_id);
                let mut keys: Vec<&str> = tokens.iter().map(|(token, _)| token.as_str()).collect();
                let mut expected: Vec<&str> =
                    ThemeToken::ALL.iter().map(|token| token.as_str()).collect();
                keys.sort_unstable();
                expected.sort_unstable();
                assert_eq!(keys, expected);
                let accent = tokens.get(ThemeToken::Accent);
                assert!(accent.starts_with('#') && accent.len() == 7);
                assert!(accent[1..].chars().all(|ch| ch.is_ascii_hexdigit()));
            }
        }
    }

    #[test]
    fn style_produces_one_custom_property_per_token() {
        let style = theme_style(ThemeId::Dark, AccentId::Verde);
        assert_eq!(style.len(), ThemeToken::ALL.len());
        let dark_tokens = theme_tokens(ThemeId::Dark, AccentId::Verde);
        assert_eq!(style["--bg"], dark_tokens.get(ThemeToken::Bg));
        assert_eq!(style["--surface-2"], dark_tokens.get(ThemeToken::Surface2));
        assert_eq!(
            style["--on-accent-strong"],
            dark_tokens.get(ThemeToken::OnAccentStrong)
        );
    }

    #[test]
    fn names_with_digits_keep_the_hyphen() {
        assert_eq!(theme_variable(ThemeToken::Surface2), "--surface-2");
        assert_eq!(theme_variable(ThemeToken::Muted2), "--muted-2");
        assert_eq!(theme_variable(ThemeToken::BgDeep), "--bg-deep");
    }

    #[test]
    fn resolves_unknown_values_to_defaults() {
        assert_eq!(
            resolve_theme_selection(None, None),
            ThemeSelection {
                theme: DEFAULT_THEME,
                accent: DEFAULT_ACCENT,
            }
        );
        assert_eq!(
            resolve_theme_selection(Some("claro"), Some("morado")),
            ThemeSelection {
                theme: ThemeId::Dark,
                accent: AccentId::Verde,
            }
        );
        assert_eq!(
            resolve_theme_selection(Some("light"), Some("azul")),
            ThemeSelection {
                theme: ThemeId::Light,
                accent: AccentId::Azul,
            }
        );
        assert_eq!(
            resolve_theme_selection(Some("pitch"), Some("verde")),
            ThemeSelection {
                theme: ThemeId::Pitch,
                accent: AccentId::Verde,
            }
        );
    }

    #[test]
    fn pitch_black_keeps_pure_black_background() {
        let tokens = theme_tokens(ThemeId::Pitch, AccentId::Azul);
        assert_eq!(tokens.get(ThemeToken::Bg), "#000000");
        assert_eq!(tokens.get(ThemeToken::BgDeep), "#000000");
        assert_eq!(tokens.get(ThemeToken::Text), "#d4d4d4");
    }

    #[test]
    fn main_and_secondary_text_are_legible_in_all_themes_and_accents() {
        for theme_id in ThemeId::ALL {
            for accent_id in AccentId::ALL {
                let t = theme_tokens(theme_id, accent_id);
                let label = format!("{}/{}", theme_id.as_str(), accent_id.as_str());
                assert!(
                    ratio(t.get(ThemeToken::Text), t.get(ThemeToken::Bg)) >= 7.0,
                    "{label} text/bg"
                );
                assert!(
                    ratio(t.get(ThemeToken::Text), t.get(ThemeToken::Surface)) >= 7.0,
                    "{label} text/surface"
                );
                assert!(
                    ratio(t.get(ThemeToken::TextSoft), t.get(ThemeToken::Surface)) >= 4.5,
                    "{label} textSoft/surface"
                );
                assert!(
                    ratio(t.get(ThemeToken::Muted), t.get(ThemeToken::Bg)) >= 4.5,
                    "{label} muted/bg"
                );
            }
        }
    }

    #[test]
    fn accent_states_and_on_accent_text_meet_contrast() {
        for theme_id in ThemeId::ALL {
            for accent_id in AccentId::ALL {
                let t = theme_tokens(theme_id, accent_id);
                let label = format!("{}/{}", theme_id.as_str(), accent_id.as_str());
                assert!(
                    ratio(t.get(ThemeToken::Accent), t.get(ThemeToken::Surface)) >= 4.5,
                    "{label} accent"
                );
                assert!(
                    ratio(t.get(ThemeToken::OnAccent), t.get(ThemeToken::Accent)) >= 4.5,
                    "{label} onAccent"
                );
                assert!(
                    ratio(t.get(ThemeToken::Danger), t.get(ThemeToken::Bg)) >= 4.5,
                    "{label} danger"
                );
                assert!(
                    ratio(t.get(ThemeToken::Warning), t.get(ThemeToken::Bg)) >= 4.5,
                    "{label} warning"
                );
                assert!(
                    ratio(t.get(ThemeToken::Info), t.get(ThemeToken::Bg)) >= 4.5,
                    "{label} info"
                );
            }
        }
    }

    #[test]
    fn accents_are_different_from_each_other() {
        let accents: Vec<&str> = AccentId::ALL
            .iter()
            .map(|id| theme_tokens(ThemeId::Dark, *id).get(ThemeToken::Accent))
            .collect();
        let unique: std::collections::BTreeSet<&str> = accents.iter().copied().collect();
        assert_eq!(unique.len(), AccentId::ALL.len());
    }

    #[test]
    fn contrast_ratio_rejects_unsupported_colors() {
        assert_eq!(contrast_ratio("rgba(0,0,0,0.5)", "#ffffff"), None);
    }
}
