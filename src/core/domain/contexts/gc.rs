//! Presentación común de la recolección de contextos, portada de
//! `OpenConfApp/src/domain/contexts/gc.ts`.
//!
//! Reutiliza `ContextCandidate` de `core::context_gc` para no duplicar el tipo
//! de candidato.

use crate::core::context_gc::ContextCandidate;

/// Suma los tamaños de los contextos elegidos.
pub fn total_bytes(candidates: &[ContextCandidate]) -> u64 {
    candidates
        .iter()
        .map(|candidate| candidate.size_bytes)
        .sum()
}

/// Tamaño legible con unidades binarias; sin decimales por debajo de 10.
pub fn format_bytes(bytes: f64) -> String {
    if !bytes.is_finite() || bytes <= 0.0 {
        return "0 B".into();
    }
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut exponent = 0usize;
    let mut value = bytes;
    while value >= 1024.0 && exponent + 1 < UNITS.len() {
        value /= 1024.0;
        exponent += 1;
    }
    let digits = if exponent == 0 || value >= 10.0 { 0 } else { 1 };
    format!("{value:.digits$} {}", UNITS[exponent])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(hash: &str, size_bytes: u64) -> ContextCandidate {
        ContextCandidate {
            hash: hash.into(),
            root: Some("/repo".into()),
            size_bytes,
            updated_at: 0,
            stale_workspaces: Vec::new(),
        }
    }

    #[test]
    fn suma_y_formatea_bytes() {
        assert_eq!(
            total_bytes(&[candidate("h1", 2048), candidate("h2", 1024)]),
            3072
        );
        assert_eq!(format_bytes(0.0), "0 B");
        assert_eq!(format_bytes(2048.0), "2.0 kB");
        assert_eq!(format_bytes((15 * 1024 * 1024) as f64), "15 MB");
    }

    #[test]
    fn casos_limite_de_unidades_y_valores_invalidos() {
        assert_eq!(format_bytes(-1.0), "0 B");
        assert_eq!(format_bytes(f64::NAN), "0 B");
        assert_eq!(format_bytes(f64::INFINITY), "0 B");
        assert_eq!(format_bytes(1.0), "1 B");
        assert_eq!(format_bytes(512.0), "512 B");
        assert_eq!(format_bytes(1024.0), "1.0 kB");
        assert_eq!(format_bytes((10 * 1024) as f64), "10 kB");
        assert_eq!(format_bytes((1024 * 1024) as f64), "1.0 MB");
        assert_eq!(
            format_bytes((1024_i64.pow(4)) as f64),
            "1.0 TB"
        );
        assert_eq!(
            format_bytes(2048.0 * 1024_f64.powi(4)),
            "2048 TB"
        );
    }

    #[test]
    fn total_sin_candidatos_es_cero() {
        assert_eq!(total_bytes(&[]), 0);
    }
}
