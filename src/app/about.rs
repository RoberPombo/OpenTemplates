//! Metadatos del diálogo «Acerca de» y atribución de Slint.
//!
//! La app usa Slint bajo la licencia Royalty-free 2.0 (o GPL-3.0) a cambio de
//! mostrar `AboutSlint` y la atribución en un diálogo accesible; ver
//! `docs/migracion-slint.md`.

pub const APP_NAME: &str = "OpenTemplates";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_LICENSE: &str = "MIT";
pub const SLINT_VERSION: &str = "1.19.1";
pub const SLINT_HOMEPAGE: &str = "https://slint.dev/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutInfo {
    pub app_name: String,
    pub app_version: String,
    pub app_license: String,
    pub description: String,
    pub slint_version: String,
    pub slint_attribution: String,
}

pub fn about_info() -> AboutInfo {
    AboutInfo {
        app_name: APP_NAME.into(),
        app_version: APP_VERSION.into(),
        app_license: APP_LICENSE.into(),
        description: "Contextos de opencode compartidos por huella y perfiles por sesión."
            .into(),
        slint_version: SLINT_VERSION.into(),
        slint_attribution: format!(
            "Interfaz construida con Slint {SLINT_VERSION}, disponible bajo la licencia \
             Slint Royalty-free Desktop, Mobile and Web Applications 2.0 o GPL-3.0. \
             © SixtyFPS GmbH. Más información en {SLINT_HOMEPAGE}"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incluye_version_de_la_app_y_licencia_mit() {
        let info = about_info();
        assert_eq!(info.app_name, "OpenTemplates");
        assert_eq!(info.app_version, env!("CARGO_PKG_VERSION"));
        assert!(!info.app_version.is_empty());
        assert_eq!(info.app_license, "MIT");
        assert!(!info.description.is_empty());
    }

    #[test]
    fn atribucion_menciona_slint_su_version_y_las_licencias_permitidas() {
        let info = about_info();
        assert_eq!(info.slint_version, SLINT_VERSION);
        let text = &info.slint_attribution;
        assert!(text.contains("Slint 1.19.1"), "{text}");
        assert!(text.contains("Royalty-free"), "{text}");
        assert!(text.contains("2.0"), "{text}");
        assert!(text.contains("GPL-3.0"), "{text}");
        assert!(text.contains("SixtyFPS"), "{text}");
        assert!(text.contains("https://slint.dev/"), "{text}");
    }
}
