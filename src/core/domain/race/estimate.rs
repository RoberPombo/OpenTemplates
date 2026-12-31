//! Estimación de tokens y coste de una carrera antes de lanzarla, portada de
//! `OpenConfApp/src/domain/race/estimate.ts`. No conoce el estado de la carrera
//! ni la UI: recibe el prompt y los precios del catálogo.

use crate::core::model::ModelDetail;

/// Tokens de salida que se asumen al estimar el coste antes de lanzar.
pub const RACE_OUTPUT_TOKEN_ESTIMATE: i64 = 1200;
/// Margen de tokens de sistema/contexto que se suma al prompt estimado.
pub const RACE_PROMPT_OVERHEAD_TOKENS: i64 = 2000;

/// Tokens de entrada aproximados: texto/4 más el margen de sistema.
pub fn estimate_input_tokens(prompt: &str) -> i64 {
    let length = prompt.trim().chars().count() as i64;
    let tokens = (length + 3) / 4;
    tokens.max(1) + RACE_PROMPT_OVERHEAD_TOKENS
}

/// Coste estimado de una corrida; `None` si el catálogo no da precios.
pub fn estimate_run_cost(
    details: Option<&ModelDetail>,
    prompt: &str,
    output_tokens: i64,
) -> Option<f64> {
    let cost = details?.cost.as_ref()?;
    let input = cost.input;
    let output = cost.output;
    if input.is_none() && output.is_none() {
        return None;
    }
    let input_tokens = estimate_input_tokens(prompt) as f64;
    Some(
        (input.unwrap_or(0.0) * input_tokens
            + output.unwrap_or(0.0) * output_tokens as f64)
            / 1_000_000.0,
    )
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RaceEstimate {
    pub per_run: Vec<Option<f64>>,
    pub total: Option<f64>,
}

/// Estimación por corrida y total; el total solo si todos los precios existen.
pub fn estimate_race_cost(
    details: &[Option<&ModelDetail>],
    prompt: &str,
    output_tokens: i64,
) -> RaceEstimate {
    let per_run: Vec<Option<f64>> = details
        .iter()
        .map(|model| estimate_run_cost(*model, prompt, output_tokens))
        .collect();
    if per_run.is_empty() || per_run.iter().any(Option::is_none) {
        return RaceEstimate {
            per_run,
            total: None,
        };
    }
    let total = per_run.iter().map(|value| value.unwrap_or(0.0)).sum();
    RaceEstimate {
        per_run,
        total: Some(total),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::ModelCost;

    fn details(input: f64, output: f64) -> ModelDetail {
        ModelDetail {
            key: "anthropic/claude".into(),
            provider_id: "anthropic".into(),
            id: "claude".into(),
            name: "Claude".into(),
            cost: Some(ModelCost {
                input: Some(input),
                output: Some(output),
                ..ModelCost::default()
            }),
            ..ModelDetail::default()
        }
    }

    #[test]
    fn suma_prompt_y_tokens_de_salida_con_los_precios_por_millon() {
        // 40 caracteres → 10 tokens + 2000 de margen; 1200 de salida.
        let cost = estimate_run_cost(
            Some(&details(3.0, 15.0)),
            &"x".repeat(40),
            RACE_OUTPUT_TOKEN_ESTIMATE,
        )
        .unwrap();
        let expected = (2010.0 * 3.0 + 1200.0 * 15.0) / 1_000_000.0;
        assert!((cost - expected).abs() < 1e-8, "{cost} != {expected}");
    }

    #[test]
    fn sin_precios_devuelve_none_y_el_total_exige_todos() {
        let without_cost = ModelDetail {
            cost: None,
            ..details(0.0, 0.0)
        };
        assert_eq!(
            estimate_run_cost(Some(&without_cost), "hola", RACE_OUTPUT_TOKEN_ESTIMATE),
            None
        );
        let empty_prices = ModelDetail {
            cost: Some(ModelCost::default()),
            ..details(0.0, 0.0)
        };
        assert_eq!(
            estimate_run_cost(Some(&empty_prices), "hola", RACE_OUTPUT_TOKEN_ESTIMATE),
            None
        );
        assert_eq!(
            estimate_run_cost(None, "hola", RACE_OUTPUT_TOKEN_ESTIMATE),
            None
        );
        assert!(
            estimate_run_cost(
                Some(&details(3.0, 15.0)),
                "",
                RACE_OUTPUT_TOKEN_ESTIMATE
            )
            .unwrap()
                > 0.0
        );

        let first = details(3.0, 15.0);
        let partial = estimate_race_cost(
            &[Some(&first), None],
            "hola",
            RACE_OUTPUT_TOKEN_ESTIMATE,
        );
        assert_eq!(partial.per_run[1], None);
        assert_eq!(partial.total, None);

        let second = details(2.0, 4.0);
        let first_prices = details(1.0, 2.0);
        let total = estimate_race_cost(
            &[Some(&first_prices), Some(&second)],
            "hola",
            RACE_OUTPUT_TOKEN_ESTIMATE,
        );
        assert!(total.total.unwrap() > 0.0);
    }

    #[test]
    fn tokens_de_entrada_del_prompt_y_casos_limite() {
        assert_eq!(estimate_input_tokens(""), 2001);
        assert_eq!(estimate_input_tokens("   "), 2001);
        assert_eq!(estimate_input_tokens("hola"), 2001);
        assert_eq!(estimate_input_tokens(&"x".repeat(40)), 2010);
        assert_eq!(estimate_input_tokens(&"x".repeat(41)), 2011);
    }
}
