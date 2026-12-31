//! Formateadores de tiempo, tamaño, porcentaje y duración, portados de
//! `domain/shared/format.ts`.

/// Redondeo con una decimal equivalente a `Number.prototype.toFixed(1)` de JS
/// (mitades hacia arriba en valor absoluto).
fn fixed_one(value: f64) -> String {
    let scaled = (value * 10.0 + 0.5).floor() / 10.0;
    format!("{scaled:.1}")
}

/// Tiempo relativo corto: "ahora", "hace 5 min", "hace 3 h", "hace 2 d" y, a
/// partir de 30 días, fecha `dd/mm/aaaa`. Vacío si la marca no es válida.
///
/// La fecha se calcula en UTC (sin dependencias de zona horaria).
pub fn format_relative_time(timestamp: f64, now: f64) -> String {
    if !timestamp.is_finite() || timestamp <= 0.0 {
        return String::new();
    }
    let diff = now - timestamp;
    if diff < 60_000.0 {
        return "ahora".into();
    }
    let minutes = (diff / 60_000.0).floor();
    if minutes < 60.0 {
        return format!("hace {minutes:.0} min");
    }
    let hours = (minutes / 60.0).floor();
    if hours < 24.0 {
        return format!("hace {hours:.0} h");
    }
    let days = (hours / 24.0).floor();
    if days < 30.0 {
        return format!("hace {days:.0} d");
    }
    let (year, month, day) = utc_date(timestamp);
    format!("{day:02}/{month:02}/{year}")
}

/// Convierte una marca Unix en milisegundos a fecha civil UTC.
fn utc_date(timestamp_ms: f64) -> (i64, i64, i64) {
    let days = (timestamp_ms / 86_400_000.0).floor() as i64;
    // Algoritmo civil_from_days (Howard Hinnant), días desde 1970-01-01.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

/// Tamaño legible con una decimal: "512 B", "1.5 KB", "2.0 MB", "1.2 GB".
pub fn format_bytes(bytes: f64) -> String {
    if !bytes.is_finite() || bytes < 0.0 {
        return "0 B".into();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    if bytes >= GB {
        return format!("{} GB", fixed_one(bytes / GB));
    }
    if bytes >= MB {
        return format!("{} MB", fixed_one(bytes / MB));
    }
    if bytes >= KB {
        return format!("{} KB", fixed_one(bytes / KB));
    }
    format!("{} B", bytes.round())
}

/// Porcentaje con una decimal: "75.0%"; vacío si el valor no es finito.
pub fn format_percent(value: f64) -> String {
    if value.is_finite() {
        format!("{}%", fixed_one(value))
    } else {
        String::new()
    }
}

/// Duración en ms legible: "1.5s", "2m 5s"; vacío si no es positiva o finita.
pub fn format_duration(ms: f64) -> String {
    if !ms.is_finite() || ms <= 0.0 {
        return String::new();
    }
    let seconds = ms / 1000.0;
    if seconds < 60.0 {
        return format!("{}s", fixed_one(seconds));
    }
    let minutes = (seconds / 60.0).floor();
    let rest = (seconds % 60.0).round();
    format!("{minutes:.0}m {rest:.0}s")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_time_empty_for_invalid() {
        assert_eq!(format_relative_time(0.0, 1_000_000.0), "");
        assert_eq!(format_relative_time(-5.0, 1_000_000.0), "");
        assert_eq!(format_relative_time(f64::NAN, 1_000_000.0), "");
        assert_eq!(format_relative_time(f64::INFINITY, 1000.0), "");
    }

    #[test]
    fn relative_time_short_units_and_date_fallback() {
        let now = 1_000_000_000_000.0;
        assert_eq!(format_relative_time(now - 1_000.0, now), "ahora");
        assert_eq!(
            format_relative_time(now - 5.0 * 60_000.0, now),
            "hace 5 min"
        );
        assert_eq!(
            format_relative_time(now - 3.0 * 3_600_000.0, now),
            "hace 3 h"
        );
        assert_eq!(
            format_relative_time(now - 2.0 * 86_400_000.0, now),
            "hace 2 d"
        );
        // 2020-01-02T00:00:00Z
        let old = 1_577_923_200_000.0;
        assert_eq!(
            format_relative_time(old, old + 30.0 * 86_400_000.0),
            "02/01/2020"
        );
    }

    #[test]
    fn duration_empty_for_non_positive_or_non_finite() {
        assert_eq!(format_duration(0.0), "");
        assert_eq!(format_duration(-5.0), "");
        assert_eq!(format_duration(f64::NAN), "");
        assert_eq!(format_duration(f64::INFINITY), "");
    }

    #[test]
    fn duration_seconds_and_minutes() {
        assert_eq!(format_duration(1500.0), "1.5s");
        assert_eq!(format_duration(59_900.0), "59.9s");
        assert_eq!(format_duration(60_000.0), "1m 0s");
        assert_eq!(format_duration(125_000.0), "2m 5s");
    }

    #[test]
    fn bytes_units_and_invalid_values() {
        assert_eq!(format_bytes(19.0), "19 B");
        assert_eq!(format_bytes(1536.0), "1.5 KB");
        assert_eq!(format_bytes(2.0 * 1024.0 * 1024.0), "2.0 MB");
        assert_eq!(format_bytes(1.25 * 1024.0 * 1024.0 * 1024.0), "1.3 GB");
        assert_eq!(format_bytes(-1.0), "0 B");
        assert_eq!(format_bytes(f64::NAN), "0 B");
        assert_eq!(format_bytes(f64::INFINITY), "0 B");
    }

    #[test]
    fn percent_one_decimal_and_empty_when_not_finite() {
        assert_eq!(format_percent(75.0), "75.0%");
        assert_eq!(format_percent(28.57), "28.6%");
        assert_eq!(format_percent(f64::NAN), "");
        assert_eq!(format_percent(f64::INFINITY), "");
    }
}
