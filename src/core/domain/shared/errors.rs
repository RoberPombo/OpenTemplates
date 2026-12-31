//! Texto legible de errores, portado de `domain/shared/errors.ts`.

/// Texto legible de un error ya convertido a cadena.
pub fn error_text(error: &str) -> String {
    error.to_string()
}

/// Igual que `error_text`, con texto propio cuando el error es vacío.
pub fn error_text_or(error: &str, fallback: &str) -> String {
    if error.is_empty() {
        fallback.to_string()
    } else {
        error.to_string()
    }
}

/// Serializa un valor JSON como texto de error (equivalente a
/// `JSON.stringify` en JS); `null` se serializa como `"null"`.
pub fn error_text_json(value: &serde_json::Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_text_returns_string_as_is() {
        assert_eq!(error_text("fallo"), "fallo");
    }

    #[test]
    fn error_text_serializes_objects_and_null() {
        let value = serde_json::json!({ "code": 42 });
        assert_eq!(error_text_json(&value), r#"{"code":42}"#);
        assert_eq!(error_text_json(&serde_json::Value::Null), "null");
    }

    #[test]
    fn error_text_or_uses_fallback_only_when_empty() {
        assert_eq!(error_text_or("", "Error desconocido"), "Error desconocido");
        assert_eq!(error_text_or("", "otro"), "otro");
        assert_eq!(error_text_or("fallo", "Error desconocido"), "fallo");
    }
}
