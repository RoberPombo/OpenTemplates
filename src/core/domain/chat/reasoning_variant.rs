//! Variantes de razonamiento del modelo (`reasoningEffort` en OpenCode).

pub const DEFAULT: &str = "default";

/// Normaliza la variante guardada; desconocidas o vacías equivalen a `default`.
pub fn normalize(value: Option<&str>) -> &'static str {
    match value.map(str::trim).unwrap_or_default() {
        "none" => "none",
        "low" => "low",
        "medium" => "medium",
        "high" => "high",
        "xhigh" => "xhigh",
        _ => DEFAULT,
    }
}

/// Variante efectiva que se envía a OpenCode; `None` para la predeterminada.
pub fn selected(value: Option<&str>) -> Option<&'static str> {
    let normalized = normalize(value);
    (normalized != DEFAULT).then_some(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliza_y_distingue_default() {
        assert_eq!(normalize(Some("none")), "none");
        assert_eq!(normalize(Some("bogus")), DEFAULT);
        assert_eq!(normalize(None), DEFAULT);
        assert_eq!(selected(Some("default")), None);
        assert_eq!(selected(Some("none")), Some("none"));
        assert_eq!(selected(Some("high")), Some("high"));
    }
}
