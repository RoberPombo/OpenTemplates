//! Uso de la sesión y del workspace, portado de
//! `OpenConfApp/src/domain/chat/usage.ts`.
//!
//! Mapeo desde los mensajes del servidor, ratios del inspector, agregación de
//! `session.stats` y formato de números.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

use super::messages::{MessageModel, RawSessionCacheTokens, RawSessionMessage};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionUsage {
    pub cost: f64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub model: Option<MessageModel>,
}

/// Primer asistente con tokens (la lista llega en orden descendente).
pub fn to_session_usage(
    messages: &[RawSessionMessage],
    info_cost: Option<f64>,
) -> Option<SessionUsage> {
    let assistant = messages
        .iter()
        .find(|item| item.message.kind.as_deref() == Some("assistant") && item.tokens.is_some())?;
    let tokens = assistant.tokens.as_ref()?;
    Some(SessionUsage {
        cost: info_cost.or(assistant.cost).unwrap_or(0.0),
        input: tokens.input,
        output: tokens.output,
        cache_read: tokens.cache.read,
        cache_write: tokens.cache.write,
        model: assistant.message.model.as_ref().map(|model| MessageModel {
            provider_id: model.provider_id.clone(),
            id: model.id.clone(),
        }),
    })
}

pub fn context_ratio(session: Option<&SessionUsage>, context_limit: Option<f64>) -> Option<f64> {
    let session = session?;
    let limit = context_limit.filter(|limit| *limit != 0.0)?;
    if !limit.is_finite() {
        return None;
    }
    let used = session.input + session.cache_read + session.cache_write;
    Some(used as f64 / limit)
}

pub fn cache_ratio(session: Option<&SessionUsage>) -> Option<f64> {
    let session = session?;
    let total = session.input + session.cache_read;
    if total == 0 {
        None
    } else {
        Some(session.cache_read as f64 / total as f64)
    }
}

/// Medidor de consumo de una ventana (rolling/semanal/mensual).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageMeter {
    pub percent: f64,
    pub resets_at: i64,
}

/// Presupuesto de gasto con su ventana de reinicio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageBudget {
    pub id: String,
    pub limit: f64,
    pub spent: f64,
    pub resets_at: i64,
}

/// Límites de uso del proveedor que pinta el inspector.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub go: Option<UsageGoLimits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budgets: Option<Vec<UsageBudget>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageGoLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolling: Option<UsageMeter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekly: Option<UsageMeter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly: Option<UsageMeter>,
}

/// Contadores de tokens tal como los agrupa `session.stats`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageTokens {
    pub input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache: RawSessionCacheTokens,
}

/// Modelo que consumió tokens; `variant` solo aparece si el servidor lo separa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageModelRef {
    #[serde(rename = "providerID")]
    pub provider_id: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageModelBreakdown {
    pub model: UsageModelRef,
    pub steps: u64,
    pub tokens: UsageTokens,
    pub cost: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageActivityDay {
    pub date: String,
    pub steps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageStatsRange {
    pub from: i64,
    pub to: i64,
}

/// Consumo acumulado de un workspace (`session.stats`) ya estrechado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceStats {
    pub range: UsageStatsRange,
    pub sessions: u64,
    pub subagents: u64,
    pub prompts: u64,
    pub steps: u64,
    pub tokens: UsageTokens,
    pub cost: f64,
    pub active_days: u64,
    pub streak: u64,
    pub activity: Vec<UsageActivityDay>,
    pub models: Vec<UsageModelBreakdown>,
}

/// Rangos que ofrece el Inspector para el consumo acumulado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UsageRange {
    #[serde(rename = "7d")]
    SevenDays,
    #[serde(rename = "30d")]
    ThirtyDays,
    #[serde(rename = "total")]
    Total,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UsageTools {
    None,
    Summary,
    Detail,
}

/// Parámetros de `session.stats`; `tools: "none"` evita el detalle de tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageStatsInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    pub tools: UsageTools,
}

const DAY_MS: i64 = 86_400_000;

/// Ventana de consulta para un rango. Los rangos son móviles (desde `now`),
/// no naturales; `total` omite los extremos para usar todo el historial.
pub fn usage_stats_input(range: UsageRange, now: i64, timezone: Option<&str>) -> UsageStatsInput {
    let timezone = timezone.map(str::to_string);
    if range == UsageRange::Total {
        return UsageStatsInput {
            from: None,
            to: None,
            timezone,
            tools: UsageTools::None,
        };
    }
    let days = if range == UsageRange::SevenDays {
        7
    } else {
        30
    };
    UsageStatsInput {
        from: Some(now - days * DAY_MS),
        to: Some(now),
        timezone,
        tools: UsageTools::None,
    }
}

/// Serializa un importe de presupuesto; vacío, cero, negativo o inválido → None.
pub fn parse_budget_usd(value: Option<&str>) -> Option<f64> {
    let raw = value?.trim().replacen(',', ".", 1);
    if raw.is_empty() {
        return None;
    }
    let amount: f64 = raw.parse().ok()?;
    if !amount.is_finite() || amount <= 0.0 {
        return None;
    }
    Some(amount)
}

/// Proporción gastada del presupuesto; None si no hay presupuesto válido.
pub fn budget_ratio(cost: f64, budget: Option<f64>) -> Option<f64> {
    let budget = budget?;
    if !budget.is_finite() || budget <= 0.0 || !cost.is_finite() {
        return None;
    }
    Some(cost.max(0.0) / budget)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BudgetLevel {
    Ok,
    Warning,
    Over,
}

pub const BUDGET_WARNING_RATIO: f64 = 0.8;
pub const BUDGET_ALERT_THRESHOLDS: [f64; 2] = [BUDGET_WARNING_RATIO, 1.0];

pub fn budget_level(cost: f64, budget: Option<f64>) -> Option<BudgetLevel> {
    let ratio = budget_ratio(cost, budget)?;
    if ratio >= 1.0 {
        Some(BudgetLevel::Over)
    } else if ratio >= BUDGET_WARNING_RATIO {
        Some(BudgetLevel::Warning)
    } else {
        Some(BudgetLevel::Ok)
    }
}

/// Umbrales alcanzados por el coste, para avisar una vez por umbral y día.
pub fn crossed_budget_thresholds(cost: f64, budget: Option<f64>) -> Vec<f64> {
    let Some(ratio) = budget_ratio(cost, budget) else {
        return Vec::new();
    };
    BUDGET_ALERT_THRESHOLDS
        .into_iter()
        .filter(|threshold| ratio >= *threshold)
        .collect()
}

/// Día local (`YYYY-MM-DD`) para deduplicar avisos de presupuesto.
pub fn budget_day(now: f64, timezone: Option<&str>) -> String {
    if !now.is_finite() {
        return String::new();
    }
    let Ok(timestamp) = Timestamp::from_millisecond(now as i64) else {
        return String::new();
    };
    let tz = timezone
        .filter(|tz| !tz.is_empty())
        .and_then(|tz| TimeZone::get(tz).ok())
        .unwrap_or_else(TimeZone::system);
    timestamp.to_zoned_datetime(tz).strftime("%Y-%m-%d").to_string()
}

pub struct BudgetAlertInput<'a> {
    pub workspace_name: &'a str,
    pub threshold: f64,
    pub cost: f64,
    pub budget: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetAlertMessage {
    pub title: String,
    pub body: String,
}

/// Texto del aviso nativo; el componente decide cuándo enviarlo.
pub fn budget_alert_message(input: &BudgetAlertInput<'_>) -> BudgetAlertMessage {
    let ratio = budget_ratio(input.cost, Some(input.budget)).unwrap_or(0.0);
    let percent = (ratio * 100.0).round();
    BudgetAlertMessage {
        title: format!("{} · presupuesto", input.workspace_name),
        body: if input.threshold >= 1.0 {
            format!(
                "Presupuesto superado: {} de {}.",
                format_cost(input.cost),
                format_cost(input.budget)
            )
        } else {
            format!(
                "Vas al {percent:.0}% del presupuesto: {} de {}.",
                format_cost(input.cost),
                format_cost(input.budget)
            )
        },
    }
}

/// Suma de todos los tokens contabilizados (entrada, salida, razonamiento y caché).
pub fn total_tokens(tokens: &UsageTokens) -> u64 {
    tokens.input + tokens.output + tokens.reasoning + tokens.cache.read + tokens.cache.write
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageActivityBar {
    pub date: String,
    pub steps: u64,
    pub ratio: f64,
}

/// Barras de actividad normalizadas al día con más pasos. Se muestran los
/// últimos `limit` días activos para que un rango total no infle el inspector.
pub fn activity_bars(activity: &[UsageActivityDay], limit: usize) -> Vec<UsageActivityBar> {
    if limit == 0 {
        return Vec::new();
    }
    let visible = if activity.len() > limit {
        &activity[activity.len() - limit..]
    } else {
        activity
    };
    let peak = visible.iter().map(|day| day.steps).max().unwrap_or(0);
    visible
        .iter()
        .map(|day| UsageActivityBar {
            date: day.date.clone(),
            steps: day.steps,
            ratio: if peak > 0 {
                day.steps as f64 / peak as f64
            } else {
                0.0
            },
        })
        .collect()
}

/// Desglose por modelo ordenado por coste; empata por pasos y clave estable.
pub fn sort_model_usage(models: &[UsageModelBreakdown]) -> Vec<UsageModelBreakdown> {
    let mut sorted = models.to_vec();
    sorted.sort_by(|a, b| {
        b.cost
            .partial_cmp(&a.cost)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.steps.cmp(&a.steps))
            .then_with(|| usage_model_key(&a.model).cmp(&usage_model_key(&b.model)))
    });
    sorted
}

pub fn usage_model_key(model: &UsageModelRef) -> String {
    format!("{}/{}", model.provider_id, model.id)
}

fn group_digits(digits: &str) -> String {
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (len - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Entero con separador de miles (`1,234`); nunca notación científica.
pub fn format_count(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let rounded = value.max(0.0).round();
    if rounded > u64::MAX as f64 {
        return "0".to_string();
    }
    group_digits(&(rounded as u64).to_string())
}

/// Tokens legibles: agrupados hasta 9.999 y abreviados con `k`/`M` a partir
/// de ahí, para que el inspector no muestre cifras de siete dígitos.
pub fn format_tokens(value: f64) -> String {
    if !value.is_finite() || value <= 0.0 {
        return "0".to_string();
    }
    if value >= 1_000_000.0 {
        return format!("{:.1}M", value / 1_000_000.0);
    }
    if value >= 10_000.0 {
        return format!("{:.1}k", value / 1000.0);
    }
    format_count(value)
}

/// Coste en USD: tres decimales solo por debajo de 1; el resto con dos y miles.
pub fn format_cost(value: f64) -> String {
    if !value.is_finite() || value <= 0.0 {
        return "$0.000".to_string();
    }
    if value < 1.0 {
        return format!("${value:.3}");
    }
    let formatted = format!("{value:.2}");
    let (integer, decimals) = formatted.split_once('.').unwrap_or((&formatted, ""));
    format!("${}.{}", group_digits(integer), decimals)
}

/// Etiqueta corta de un día de actividad (`2026-11-23` → `23/11`).
pub fn format_activity_day(date: &str) -> String {
    let bytes = date.as_bytes();
    let is_digit = |b: u8| b.is_ascii_digit();
    if bytes.len() == 10
        && bytes[0..4].iter().all(|b| is_digit(*b))
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(|b| is_digit(*b))
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(|b| is_digit(*b))
    {
        format!("{}/{}", &date[8..10], &date[5..7])
    } else {
        date.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn raw(value: serde_json::Value) -> RawSessionMessage {
        serde_json::from_value(value).unwrap()
    }

    fn usage() -> SessionUsage {
        SessionUsage {
            cost: 0.02,
            input: 1000,
            output: 200,
            cache_read: 3000,
            cache_write: 500,
            model: Some(MessageModel {
                provider_id: "anthropic".into(),
                id: "claude".into(),
            }),
        }
    }

    fn tokens() -> UsageTokens {
        UsageTokens {
            input: 10,
            output: 5,
            reasoning: 2,
            cache: RawSessionCacheTokens { read: 3, write: 1 },
        }
    }

    #[test]
    fn to_session_usage_toma_el_primer_asistente_con_tokens() {
        let assistant = json!({
            "type": "assistant",
            "cost": 0.01,
            "tokens": { "input": 1000, "output": 200, "cache": { "read": 3000, "write": 500 } },
            "model": { "providerID": "anthropic", "id": "claude" }
        });
        let newer = json!({
            "type": "assistant",
            "cost": 0.5,
            "tokens": { "input": 1, "output": 1, "cache": { "read": 0, "write": 0 } }
        });
        let result = to_session_usage(&[raw(newer), raw(assistant.clone())], None).unwrap();
        assert_eq!(result.input, 1);
    }

    #[test]
    fn to_session_usage_prioriza_coste_info_y_degradacion() {
        let assistant = json!({
            "type": "assistant",
            "cost": 0.01,
            "tokens": { "input": 1000, "output": 200, "cache": { "read": 3000, "write": 500 } },
            "model": { "providerID": "anthropic", "id": "claude" }
        });
        assert_eq!(
            to_session_usage(&[raw(assistant.clone())], Some(0.9))
                .unwrap()
                .cost,
            0.9
        );
        assert_eq!(
            to_session_usage(&[raw(assistant.clone())], None)
                .unwrap()
                .cost,
            0.01
        );
        let no_cost = json!({
            "type": "assistant",
            "tokens": { "input": 1000, "output": 200, "cache": { "read": 3000, "write": 500 } },
            "model": { "providerID": "anthropic", "id": "claude" }
        });
        assert_eq!(to_session_usage(&[raw(no_cost)], None).unwrap().cost, 0.0);
    }

    #[test]
    fn to_session_usage_sin_asistente_o_modelo() {
        assert!(to_session_usage(&[], None).is_none());
        assert!(to_session_usage(&[raw(json!({ "type": "user" }))], None).is_none());
        assert!(to_session_usage(&[raw(json!({ "type": "assistant" }))], None).is_none());

        let without_model = raw(json!({
            "type": "assistant",
            "tokens": { "input": 1, "output": 2, "cache": { "read": 3, "write": 4 } }
        }));
        assert!(
            to_session_usage(&[without_model], None)
                .unwrap()
                .model
                .is_none()
        );
    }

    #[test]
    fn context_ratio_y_cache_ratio() {
        let session = usage();
        assert!(
            (context_ratio(Some(&session), Some(9000.0)).unwrap() - 4500.0 / 9000.0).abs() < 1e-9
        );
        assert!(context_ratio(None, Some(9000.0)).is_none());
        assert!(context_ratio(Some(&session), None).is_none());
        assert!(context_ratio(Some(&session), Some(0.0)).is_none());

        assert!((cache_ratio(Some(&session)).unwrap() - 3000.0 / 4000.0).abs() < 1e-9);
        assert!(cache_ratio(None).is_none());
        let empty = SessionUsage {
            input: 0,
            cache_read: 0,
            ..session
        };
        assert!(cache_ratio(Some(&empty)).is_none());
    }

    #[test]
    fn usage_stats_input_ventanas_moviles_y_total() {
        let now = 10_000_000_000i64;
        assert_eq!(
            usage_stats_input(UsageRange::SevenDays, now, Some("Europe/Madrid")),
            UsageStatsInput {
                from: Some(now - 7 * 86_400_000),
                to: Some(now),
                timezone: Some("Europe/Madrid".into()),
                tools: UsageTools::None,
            }
        );
        assert_eq!(
            usage_stats_input(UsageRange::ThirtyDays, now, None),
            UsageStatsInput {
                from: Some(now - 30 * 86_400_000),
                to: Some(now),
                timezone: None,
                tools: UsageTools::None,
            }
        );
        assert_eq!(
            usage_stats_input(UsageRange::Total, 1, Some("UTC")),
            UsageStatsInput {
                from: None,
                to: None,
                timezone: Some("UTC".into()),
                tools: UsageTools::None,
            }
        );
    }

    #[test]
    fn formato_de_coste_tokens_y_contadores() {
        assert_eq!(format_cost(0.0), "$0.000");
        assert_eq!(format_cost(0.0123), "$0.012");
        assert_eq!(format_cost(0.5), "$0.500");
        assert_eq!(format_cost(1.0), "$1.00");
        assert_eq!(format_cost(12.345), "$12.35");
        assert_eq!(format_cost(1234.5), "$1,234.50");

        assert_eq!(format_tokens(0.0), "0");
        assert_eq!(format_tokens(500.0), "500");
        assert_eq!(format_tokens(6710.0), "6,710");
        assert_eq!(format_tokens(12_345.0), "12.3k");
        assert_eq!(format_tokens(100_000.0), "100.0k");
        assert_eq!(format_tokens(1_500_000.0), "1.5M");

        assert_eq!(format_count(12_345.0), "12,345");
        assert_eq!(format_count(f64::NAN), "0");

        assert_eq!(format_activity_day("2026-11-23"), "23/11");
        assert_eq!(format_activity_day("sin-fecha"), "sin-fecha");
        assert_eq!(total_tokens(&tokens()), 21);
    }

    #[test]
    fn actividad_y_modelos() {
        let bars = activity_bars(
            &[
                UsageActivityDay {
                    date: "2026-11-20".into(),
                    steps: 1,
                },
                UsageActivityDay {
                    date: "2026-11-21".into(),
                    steps: 4,
                },
                UsageActivityDay {
                    date: "2026-11-22".into(),
                    steps: 2,
                },
            ],
            2,
        );
        assert_eq!(
            bars,
            vec![
                UsageActivityBar {
                    date: "2026-11-21".into(),
                    steps: 4,
                    ratio: 1.0,
                },
                UsageActivityBar {
                    date: "2026-11-22".into(),
                    steps: 2,
                    ratio: 0.5,
                },
            ]
        );
        assert_eq!(
            activity_bars(
                &[UsageActivityDay {
                    date: "2026-11-20".into(),
                    steps: 0,
                }],
                30,
            )[0]
            .ratio,
            0.0
        );
        assert!(activity_bars(&[], 10).is_empty());
        assert!(
            activity_bars(
                &[UsageActivityDay {
                    date: "2026-11-20".into(),
                    steps: 1,
                }],
                0,
            )
            .is_empty()
        );

        let model = |id: &str, cost: f64, steps: u64| UsageModelBreakdown {
            model: UsageModelRef {
                provider_id: "p".into(),
                id: id.into(),
                variant: None,
            },
            steps,
            tokens: UsageTokens {
                input: 0,
                output: 0,
                reasoning: 0,
                cache: RawSessionCacheTokens::default(),
            },
            cost,
        };
        let sorted =
            sort_model_usage(&[model("b", 1.0, 2), model("a", 1.0, 2), model("c", 2.0, 1)]);
        let ids: Vec<_> = sorted.iter().map(|entry| entry.model.id.as_str()).collect();
        assert_eq!(ids, vec!["c", "a", "b"]);
    }

    #[test]
    fn presupuesto_parseo_ratios_umbrales_y_aviso() {
        assert_eq!(parse_budget_usd(Some(" 12,5 ")), Some(12.5));
        assert_eq!(parse_budget_usd(Some("20")), Some(20.0));
        assert_eq!(parse_budget_usd(Some("")), None);
        assert_eq!(parse_budget_usd(Some("0")), None);
        assert_eq!(parse_budget_usd(Some("-3")), None);
        assert_eq!(parse_budget_usd(Some("abc")), None);
        assert_eq!(parse_budget_usd(None), None);

        assert_eq!(budget_ratio(5.0, Some(10.0)), Some(0.5));
        assert_eq!(budget_ratio(5.0, None), None);
        assert_eq!(budget_ratio(-5.0, Some(10.0)), Some(0.0));
        assert_eq!(budget_level(7.9, Some(10.0)), Some(BudgetLevel::Ok));
        assert_eq!(budget_level(8.0, Some(10.0)), Some(BudgetLevel::Warning));
        assert_eq!(budget_level(10.0, Some(10.0)), Some(BudgetLevel::Over));
        assert_eq!(budget_level(1.0, None), None);

        assert_eq!(
            crossed_budget_thresholds(5.0, Some(10.0)),
            Vec::<f64>::new()
        );
        assert_eq!(crossed_budget_thresholds(8.0, Some(10.0)), vec![0.8]);
        assert_eq!(crossed_budget_thresholds(12.0, Some(10.0)), vec![0.8, 1.0]);
        assert_eq!(crossed_budget_thresholds(12.0, None), Vec::<f64>::new());

        assert_eq!(
            budget_alert_message(&BudgetAlertInput {
                workspace_name: "Demo",
                threshold: 1.0,
                cost: 12.0,
                budget: 10.0,
            }),
            BudgetAlertMessage {
                title: "Demo · presupuesto".into(),
                body: "Presupuesto superado: $12.00 de $10.00.".into(),
            }
        );
        assert_eq!(
            budget_alert_message(&BudgetAlertInput {
                workspace_name: "Demo",
                threshold: 0.8,
                cost: 8.0,
                budget: 10.0,
            }),
            BudgetAlertMessage {
                title: "Demo · presupuesto".into(),
                body: "Vas al 80% del presupuesto: $8.00 de $10.00.".into(),
            }
        );
    }

    #[test]
    fn budget_day_por_zona_horaria() {
        let now: f64 = "2026-11-23T23:30:00Z"
            .parse::<Timestamp>()
            .unwrap()
            .as_millisecond() as f64;
        assert_eq!(budget_day(now, Some("UTC")), "2026-11-23");
        assert_eq!(budget_day(now, Some("Europe/Madrid")), "2026-11-24");
        assert_eq!(budget_day(f64::NAN, None), "");
        assert_eq!(
            budget_day(now, Some("Zona/Inexistente")),
            budget_day(now, None)
        );
    }
}
