//! Validación de enlaces externos, portada de `domain/shared/url.ts`.

/// Enlaces que se pueden pintar en la UI. El contenido que llega del agente es
/// dato no confiable: se admiten http(s), mailto y rutas relativas, y se
/// descartan esquemas ejecutables (`javascript:`, `data:`, `vbscript:`…).
pub fn safe_external_url(raw: Option<&str>) -> Option<String> {
    let value = raw?.trim();
    if value.is_empty() {
        return None;
    }
    // Los caracteres de control y los espacios permiten escribir `java\nscript:`
    // y que el navegador lo interprete como esquema ejecutable.
    let compact: String = value
        .chars()
        .filter(|ch| {
            let code = *ch as u32;
            code > 0x20 && code != 0x7f
        })
        .collect();
    let lower = compact.to_ascii_lowercase();
    const EXECUTABLE_SCHEMES: [&str; 5] = ["javascript:", "data:", "vbscript:", "file:", "blob:"];
    if EXECUTABLE_SCHEMES.iter().any(|prefix| lower.starts_with(prefix)) {
        return None;
    }
    if let Some(scheme) = scheme_of(&compact) {
        if !matches!(scheme.as_str(), "http" | "https" | "mailto") {
            return None;
        }
    }
    Some(value.to_string())
}

/// Extrae el esquema de `^([a-z][a-z0-9+.-]*):` (sin distinguir mayúsculas).
fn scheme_of(value: &str) -> Option<String> {
    let mut chars = value.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let mut scheme = String::from(first.to_ascii_lowercase());
    for ch in chars {
        if ch == ':' {
            return Some(scheme);
        }
        if ch.is_ascii_alphanumeric() || matches!(ch, '+' | '.' | '-') {
            scheme.push(ch.to_ascii_lowercase());
        } else {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_http_https_mailto_and_relative() {
        assert_eq!(
            safe_external_url(Some("https://example.com/a?b=1")),
            Some("https://example.com/a?b=1".into())
        );
        assert_eq!(
            safe_external_url(Some("mailto:hola@example.com")),
            Some("mailto:hola@example.com".into())
        );
        assert_eq!(
            safe_external_url(Some("/docs/guia")),
            Some("/docs/guia".into())
        );
        assert_eq!(safe_external_url(Some("#seccion")), Some("#seccion".into()));
    }

    #[test]
    fn rejects_executable_schemes_even_with_spaces_or_uppercase() {
        assert_eq!(safe_external_url(Some("javascript:alert(1)")), None);
        assert_eq!(safe_external_url(Some("Java\nScript:alert(1)")), None);
        assert_eq!(
            safe_external_url(Some("data:text/html,<script>1</script>")),
            None
        );
        assert_eq!(safe_external_url(Some("vbscript:msgbox(1)")), None);
        assert_eq!(safe_external_url(Some("file:///etc/passwd")), None);
        assert_eq!(safe_external_url(Some("blob:https://example.com/x")), None);
    }

    #[test]
    fn empty_or_null_returns_none() {
        assert_eq!(safe_external_url(Some("")), None);
        assert_eq!(safe_external_url(Some("   ")), None);
        assert_eq!(safe_external_url(None), None);
    }
}
