//! Objetivo de sesión («deja los tests en verde»): estado, persistencia y
//! avance del bucle que reintenta turnos hasta cumplirlo, bloquearse o agotar
//! el límite que fija el usuario, portado de
//! `OpenConfApp/src/domain/chat/goals.ts`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::messages::ChatRole;
use super::selection::ModelRef;

/// Turnos por defecto al crear un objetivo; el usuario puede subirlos o bajarlos.
pub const DEFAULT_GOAL_TURNS: i64 = 5;
pub const MAX_GOAL_TURNS: i64 = 20;
/// Nombre de la pregunta de elección que responde el evaluador.
pub const GOAL_DECISION_NAME: &str = "goal_state";
pub const GOAL_VERDICTS: [&str; 3] = ["continue", "done", "blocked"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GoalVerdict {
    Continue,
    Done,
    Blocked,
}

impl GoalVerdict {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "continue" => Some(Self::Continue),
            "done" => Some(Self::Done),
            "blocked" => Some(Self::Blocked),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::Done => "done",
            Self::Blocked => "blocked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GoalStatus {
    Active,
    Paused,
    Done,
    Blocked,
    Exhausted,
}

impl GoalStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "paused" => Some(Self::Paused),
            "done" => Some(Self::Done),
            "blocked" => Some(Self::Blocked),
            "exhausted" => Some(Self::Exhausted),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GoalTokens {
    pub input: i64,
    pub output: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub text: String,
    pub status: GoalStatus,
    /// Turnos del agente consumidos por el objetivo (se incrementa al cerrar cada uno).
    pub turns: i64,
    pub max_turns: i64,
    /// Gasto de la sesión atribuido al objetivo desde que se creó.
    pub cost: f64,
    /// Coste de la sesión al crear el objetivo; el gasto es la diferencia.
    pub cost_baseline: f64,
    pub max_cost: Option<f64>,
    /// Tokens del evaluador acumulados en los chequeos.
    pub tokens: GoalTokens,
    pub last_verdict: Option<GoalVerdict>,
    /// Huella de la conversación en el último chequeo; detecta repeticiones sin progreso.
    pub last_fingerprint: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Decisión ya estrechada por el adaptador (sin tipos del SDK).
#[derive(Debug, Clone, PartialEq)]
pub struct GoalDecisionResult {
    pub verdict: Option<GoalVerdict>,
    pub confidence: Option<f64>,
    pub cost: f64,
    pub tokens: GoalTokens,
    /// Motivo cuando el evaluador devolvió un error en vez de una elección.
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalRequestModel {
    #[serde(rename = "providerID")]
    pub provider_id: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GoalDecisionInput {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GoalChoice {
    pub value: GoalVerdict,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GoalQuestion {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub name: String,
    pub instructions: String,
    pub choices: Vec<GoalChoice>,
}

/// Petición a `generate.decisions`, con la forma que consume el servidor.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GoalDecisionRequest {
    pub model: GoalRequestModel,
    pub input: Vec<GoalDecisionInput>,
    pub questions: Vec<GoalQuestion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalMessage {
    pub id: String,
    pub role: ChatRole,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GoalCreateInput {
    pub text: String,
    pub max_turns: Option<f64>,
    pub max_cost: Option<f64>,
    pub now: i64,
    /// Coste acumulado de la sesión al crear el objetivo.
    pub session_cost: Option<f64>,
}

pub fn clamp_turns(value: f64) -> i64 {
    if !value.is_finite() {
        return DEFAULT_GOAL_TURNS;
    }
    value.round().clamp(1.0, MAX_GOAL_TURNS as f64) as i64
}

pub fn create_goal(input: &GoalCreateInput) -> Goal {
    let baseline = match input.session_cost {
        Some(cost) if cost.is_finite() => cost.max(0.0),
        _ => 0.0,
    };
    Goal {
        text: input.text.trim().to_string(),
        status: GoalStatus::Active,
        turns: 0,
        max_turns: clamp_turns(input.max_turns.unwrap_or(DEFAULT_GOAL_TURNS as f64)),
        cost: 0.0,
        cost_baseline: baseline,
        max_cost: match input.max_cost {
            Some(cost) if cost.is_finite() => Some(cost.max(0.0)),
            _ => None,
        },
        tokens: GoalTokens::default(),
        last_verdict: None,
        last_fingerprint: None,
        created_at: input.now,
        updated_at: input.now,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditGoalInput {
    pub text: String,
    pub max_turns: f64,
    pub max_cost: Option<f64>,
    pub now: i64,
}

/// Edita texto y límites sin tocar turnos, gasto ni estado.
pub fn edit_goal(goal: &Goal, input: &EditGoalInput) -> Goal {
    let mut next = goal.clone();
    next.text = input.text.trim().to_string();
    next.max_turns = clamp_turns(input.max_turns);
    next.max_cost = match input.max_cost {
        Some(cost) if cost.is_finite() => Some(cost.max(0.0)),
        _ => None,
    };
    // El criterio cambió: la próxima evaluación no debe heredar la guarda de
    // repetición de la conversación anterior.
    next.last_verdict = None;
    next.last_fingerprint = None;
    next.updated_at = input.now;
    next
}

pub fn pause_goal(goal: &Goal, now: i64) -> Goal {
    if goal.status != GoalStatus::Active {
        return goal.clone();
    }
    let mut next = goal.clone();
    next.status = GoalStatus::Paused;
    next.updated_at = now;
    next
}

/// Reactiva un objetivo pausado, bloqueado o agotado. Limpia la última decisión
/// para que la guarda de repetición no lo detenga en el primer chequeo nuevo.
pub fn resume_goal(goal: &Goal, now: i64) -> Goal {
    if goal.status == GoalStatus::Done {
        return goal.clone();
    }
    let mut next = goal.clone();
    next.status = GoalStatus::Active;
    next.last_verdict = None;
    next.last_fingerprint = None;
    next.updated_at = now;
    next
}

pub fn is_goal_active(goal: Option<&Goal>) -> bool {
    matches!(goal, Some(goal) if goal.status == GoalStatus::Active)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecisionModelCandidate {
    pub provider_id: String,
    pub id: String,
    pub kind: Option<String>,
    pub enabled: Option<bool>,
}

/// Primer modelo habilitado con capacidad de decisión (los de chat no valen).
pub fn pick_decision_model(models: &[DecisionModelCandidate]) -> Option<ModelRef> {
    models
        .iter()
        .find(|item| item.kind.as_deref() == Some("decision") && item.enabled != Some(false))
        .map(|item| ModelRef {
            provider_id: item.provider_id.clone(),
            id: item.id.clone(),
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalLimitReason {
    MaxTurns,
    MaxCost,
}

impl GoalLimitReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MaxTurns => "max-turns",
            Self::MaxCost => "max-cost",
        }
    }
}

/// Límite alcanzado que impide continuar, si lo hay.
pub fn goal_limit_reason(goal: &Goal) -> Option<GoalLimitReason> {
    if goal.turns >= goal.max_turns {
        return Some(GoalLimitReason::MaxTurns);
    }
    if let Some(max_cost) = goal.max_cost
        && goal.cost >= max_cost
    {
        return Some(GoalLimitReason::MaxCost);
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalStopReason {
    Done,
    Blocked,
    MaxTurns,
    MaxCost,
    RepeatedDecision,
    PendingRequest,
    UserStopped,
    TurnFailed,
    NoDecision,
    Inactive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalStopNotice {
    pub title: String,
    pub body: String,
}

/// Texto del aviso nativo al parar o terminar el bucle.
pub fn describe_goal_stop(goal: &Goal, reason: GoalStopReason) -> GoalStopNotice {
    let progress = format!("{}/{} turnos", goal.turns, goal.max_turns);
    let (title, body) = match reason {
        GoalStopReason::Done => (
            "Objetivo cumplido".to_string(),
            format!("«{}» · {progress}", goal.text),
        ),
        GoalStopReason::Blocked => (
            "Objetivo bloqueado".to_string(),
            format!("«{}» necesita tu intervención", goal.text),
        ),
        GoalStopReason::MaxTurns => (
            "Objetivo agotado".to_string(),
            format!("«{}» · {progress}", goal.text),
        ),
        GoalStopReason::MaxCost => (
            "Objetivo agotado por coste".to_string(),
            format!("«{}» · ${:.3} gastados", goal.text, goal.cost),
        ),
        GoalStopReason::RepeatedDecision => (
            "Objetivo detenido".to_string(),
            format!(
                "«{}» · el evaluador repite la decisión sin progreso",
                goal.text
            ),
        ),
        GoalStopReason::TurnFailed => (
            "Objetivo pausado".to_string(),
            format!("«{}» · el turno falló", goal.text),
        ),
        GoalStopReason::UserStopped => (
            "Objetivo pausado".to_string(),
            format!("«{}» · paraste el turno", goal.text),
        ),
        GoalStopReason::NoDecision => (
            "Objetivo pausado".to_string(),
            format!("«{}» · no se pudo evaluar", goal.text),
        ),
        GoalStopReason::PendingRequest | GoalStopReason::Inactive => {
            ("Objetivo".to_string(), format!("«{}»", goal.text))
        }
    };
    GoalStopNotice { title, body }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalWaitReason {
    PendingRequest,
    Inactive,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GoalAction {
    Continue { prompt: String },
    /// No hay que hacer nada todavía; el objetivo sigue igual.
    Wait { reason: GoalWaitReason },
    Stop { reason: GoalStopReason },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GoalAdvanceInput {
    pub decision: Option<GoalDecisionResult>,
    /// Coste acumulado de la sesión tras el turno.
    pub session_cost: f64,
    /// Hay un permiso o una pregunta esperando respuesta.
    pub pending_request: bool,
    /// El usuario paró el turno a mano.
    pub user_stopped: bool,
    /// El turno terminó con error.
    pub turn_failed: bool,
    /// Huella de la conversación al cerrar el turno.
    pub fingerprint: String,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GoalAdvanceOutcome {
    pub goal: Goal,
    pub action: GoalAction,
}

fn accumulate_cost(goal: &Goal, session_cost: f64) -> f64 {
    let spent = (session_cost - goal.cost_baseline).max(0.0);
    (goal.cost.max(spent) * 1e6).round() / 1e6
}

fn add_tokens(goal: &Goal, decision: Option<&GoalDecisionResult>) -> GoalTokens {
    let Some(decision) = decision else {
        return goal.tokens;
    };
    GoalTokens {
        input: goal.tokens.input + decision.tokens.input,
        output: goal.tokens.output + decision.tokens.output,
    }
}

fn stop(goal: Goal, reason: GoalStopReason, status: GoalStatus) -> GoalAdvanceOutcome {
    let mut stopped = goal;
    stopped.status = status;
    GoalAdvanceOutcome {
        goal: stopped,
        action: GoalAction::Stop { reason },
    }
}

/// Avanza el objetivo con el cierre de un turno. Devuelve el estado siguiente y
/// la acción que debe ejecutar el hook. No hace I/O ni mira relojes: recibe la
/// decisión, el coste y las guardas ya resueltas.
pub fn advance_goal(goal: &Goal, input: &GoalAdvanceInput) -> GoalAdvanceOutcome {
    if goal.status != GoalStatus::Active {
        return GoalAdvanceOutcome {
            goal: goal.clone(),
            action: GoalAction::Wait {
                reason: GoalWaitReason::Inactive,
            },
        };
    }
    if input.pending_request {
        return GoalAdvanceOutcome {
            goal: goal.clone(),
            action: GoalAction::Wait {
                reason: GoalWaitReason::PendingRequest,
            },
        };
    }
    let turns = goal.turns + 1;
    let cost = accumulate_cost(goal, input.session_cost);
    let tokens = add_tokens(goal, input.decision.as_ref());
    let base = Goal {
        turns,
        cost,
        tokens,
        updated_at: input.now,
        ..goal.clone()
    };
    if input.user_stopped {
        return stop(base, GoalStopReason::UserStopped, GoalStatus::Paused);
    }
    if input.turn_failed {
        return stop(base, GoalStopReason::TurnFailed, GoalStatus::Paused);
    }
    let Some(decision) = input.decision.as_ref() else {
        return stop(base, GoalStopReason::NoDecision, GoalStatus::Paused);
    };
    let Some(verdict) = decision.verdict else {
        return stop(base, GoalStopReason::NoDecision, GoalStatus::Paused);
    };
    let decided = Goal {
        last_verdict: Some(verdict),
        ..base
    };
    if verdict == GoalVerdict::Done {
        return stop(decided, GoalStopReason::Done, GoalStatus::Done);
    }
    if verdict == GoalVerdict::Blocked {
        return stop(decided, GoalStopReason::Blocked, GoalStatus::Blocked);
    }
    if turns >= decided.max_turns {
        return stop(decided, GoalStopReason::MaxTurns, GoalStatus::Exhausted);
    }
    if let Some(max_cost) = decided.max_cost
        && cost >= max_cost
    {
        return stop(decided, GoalStopReason::MaxCost, GoalStatus::Exhausted);
    }
    if goal.last_verdict == Some(GoalVerdict::Continue)
        && goal.last_fingerprint.as_deref() == Some(input.fingerprint.as_str())
    {
        return stop(decided, GoalStopReason::RepeatedDecision, GoalStatus::Blocked);
    }
    let next = Goal {
        last_fingerprint: Some(input.fingerprint.clone()),
        ..decided
    };
    let prompt = goal_continuation(&next);
    GoalAdvanceOutcome {
        goal: next,
        action: GoalAction::Continue { prompt },
    }
}

/// Texto breve que recuerda el objetivo y el límite al agente.
pub fn goal_continuation(goal: &Goal) -> String {
    [
        format!("Continúa con el objetivo: «{}».", goal.text),
        format!("Llevas {} de {} turnos.", goal.turns, goal.max_turns),
        "Revisa el estado actual, completa lo que falte y verifica el resultado antes de terminar."
            .to_string(),
    ]
    .join(" ")
}

fn js_len(value: &str) -> usize {
    value.encode_utf16().count()
}

/// Huella estable de la conversación: cambia si entran mensajes o crece el último.
pub fn conversation_fingerprint(messages: &[GoalMessage]) -> String {
    let start = messages.len().saturating_sub(3);
    let tail = messages[start..]
        .iter()
        .map(|message| format!("{}:{}", message.id, js_len(&message.text)))
        .collect::<Vec<_>>()
        .join("|");
    format!("{}|{tail}", messages.len())
}

/// Petición de evaluación: objetivo + resumen recortado por caracteres (≈4
/// caracteres por token) de los mensajes más recientes.
pub fn goal_decision_request(
    goal: &Goal,
    messages: &[GoalMessage],
    model: GoalRequestModel,
    max_chars: usize,
) -> GoalDecisionRequest {
    let header = [
        format!("OBJETIVO: {}", goal.text),
        format!("TURNOS: {} de {}", goal.turns, goal.max_turns),
        format!("COSTE ACUMULADO: ${:.3}", goal.cost),
        "CONVERSACIÓN (más reciente al final):".to_string(),
    ]
    .join("\n");
    let mut budget = max_chars.max(500) as i64 - js_len(&header) as i64;
    let mut lines: Vec<String> = Vec::new();
    let mut index = messages.len();
    while index > 0 && budget > 0 {
        index -= 1;
        let message = &messages[index];
        let text = message.text.trim();
        if text.is_empty() {
            continue;
        }
        let label = match message.role {
            ChatRole::User => "usuario",
            ChatRole::Assistant => "agente",
        };
        let line = format!("[{label}] {text}");
        let line_len = js_len(&line) as i64;
        if line_len <= budget {
            lines.insert(0, line);
            budget -= line_len + 1;
            continue;
        }
        let take = budget.max(0) as usize;
        let cut: String = line.chars().take(take).collect();
        lines.insert(0, format!("{cut}…"));
        budget = 0;
    }
    let conversation = if lines.is_empty() {
        "(sin mensajes todavía)".to_string()
    } else {
        lines.join("\n")
    };
    GoalDecisionRequest {
        model,
        input: vec![GoalDecisionInput {
            kind: "text",
            text: format!("{header}\n{conversation}"),
        }],
        questions: vec![GoalQuestion {
            kind: "choice",
            name: GOAL_DECISION_NAME.to_string(),
            instructions: "Evalúa si el agente ha cumplido el objetivo a partir de la conversación. Elige «done» solo si hay evidencia de que el criterio se cumple; «continue» si queda trabajo que el agente puede hacer solo; «blocked» si necesita una decisión, una credencial o información que solo puede aportar el usuario.".to_string(),
            choices: vec![
                GoalChoice {
                    value: GoalVerdict::Continue,
                    description: "Queda trabajo que el agente puede hacer solo".to_string(),
                },
                GoalChoice {
                    value: GoalVerdict::Done,
                    description: "El objetivo está cumplido".to_string(),
                },
                GoalChoice {
                    value: GoalVerdict::Blocked,
                    description: "Bloqueado a la espera del usuario".to_string(),
                },
            ],
        }],
    }
}

/// Serializa el objetivo para preferences; JSON plano, sin campos derivados.
pub fn serialize_goal(goal: &Goal) -> String {
    serde_json::to_string(goal).unwrap_or_default()
}

fn number(value: Option<&Value>, fallback: f64) -> f64 {
    value
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .unwrap_or(fallback)
}

fn rounded_non_negative(value: f64) -> i64 {
    value.round().max(0.0) as i64
}

/// Lee un objetivo persistido; devuelve `None` si falta o está corrupto.
pub fn parse_goal(raw: Option<&str>) -> Option<Goal> {
    let raw = raw?;
    if raw.is_empty() {
        return None;
    }
    let value: Value = serde_json::from_str(raw).ok()?;
    let data = value.as_object()?;
    let text = data.get("text")?.as_str()?;
    if text.trim().is_empty() {
        return None;
    }
    let status = GoalStatus::parse(data.get("status")?.as_str()?)?;
    let empty = Map::new();
    let tokens = data
        .get("tokens")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let created_at = number(data.get("createdAt"), 0.0) as i64;
    Some(Goal {
        text: text.trim().to_string(),
        status,
        turns: rounded_non_negative(number(data.get("turns"), 0.0)),
        max_turns: clamp_turns(number(
            data.get("maxTurns"),
            DEFAULT_GOAL_TURNS as f64,
        )),
        cost: number(data.get("cost"), 0.0).max(0.0),
        cost_baseline: number(data.get("costBaseline"), 0.0).max(0.0),
        max_cost: match data.get("maxCost") {
            None | Some(Value::Null) => None,
            Some(value) => Some(number(Some(value), 0.0).max(0.0)),
        },
        tokens: GoalTokens {
            input: rounded_non_negative(number(tokens.get("input"), 0.0)),
            output: rounded_non_negative(number(tokens.get("output"), 0.0)),
        },
        last_verdict: data
            .get("lastVerdict")
            .and_then(Value::as_str)
            .and_then(GoalVerdict::parse),
        last_fingerprint: data
            .get("lastFingerprint")
            .and_then(Value::as_str)
            .map(str::to_string),
        created_at,
        updated_at: number(data.get("updatedAt"), created_at as f64) as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000;

    fn goal() -> Goal {
        create_goal(&GoalCreateInput {
            text: "deja los tests en verde".into(),
            now: NOW,
            ..Default::default()
        })
    }

    fn decision(verdict: Option<GoalVerdict>) -> GoalDecisionResult {
        GoalDecisionResult {
            verdict,
            confidence: Some(0.9),
            cost: 0.002,
            tokens: GoalTokens {
                input: 100,
                output: 20,
            },
            error: None,
        }
    }

    fn advance_input() -> GoalAdvanceInput {
        GoalAdvanceInput {
            decision: Some(decision(Some(GoalVerdict::Continue))),
            session_cost: 0.0,
            pending_request: false,
            user_stopped: false,
            turn_failed: false,
            fingerprint: "f1".into(),
            now: NOW + 1,
        }
    }

    fn advance(base: &Goal, input: GoalAdvanceInput) -> GoalAdvanceOutcome {
        advance_goal(base, &input)
    }

    #[test]
    fn crea_con_turnos_por_defecto_y_limites_normalizados() {
        let created = create_goal(&GoalCreateInput {
            text: "  arregla el lint  ".into(),
            max_turns: Some(99.0),
            max_cost: Some(1.5),
            now: NOW,
            session_cost: None,
        });
        assert_eq!(created.text, "arregla el lint");
        assert_eq!(created.status, GoalStatus::Active);
        assert_eq!(created.turns, 0);
        assert_eq!(created.max_turns, MAX_GOAL_TURNS);
        assert_eq!(created.max_cost, Some(1.5));
        assert_eq!(created.last_verdict, None);

        let fallback = create_goal(&GoalCreateInput {
            text: "x".into(),
            max_turns: Some(f64::NAN),
            now: NOW,
            ..Default::default()
        });
        assert_eq!(fallback.max_turns, DEFAULT_GOAL_TURNS);
    }

    #[test]
    fn normaliza_limites_y_baseline() {
        let created = create_goal(&GoalCreateInput {
            text: "x".into(),
            max_turns: Some(0.0),
            max_cost: Some(-3.0),
            now: NOW,
            session_cost: Some(-2.0),
        });
        assert_eq!(created.max_turns, 1);
        assert_eq!(created.max_cost, Some(0.0));
        assert_eq!(created.cost_baseline, 0.0);

        let nan_cost = create_goal(&GoalCreateInput {
            text: "x".into(),
            max_cost: Some(f64::NAN),
            now: NOW,
            session_cost: Some(f64::INFINITY),
            ..Default::default()
        });
        assert_eq!(nan_cost.max_cost, None);
        assert_eq!(nan_cost.cost_baseline, 0.0);
    }

    #[test]
    fn serializa_y_recupera_y_descarta_corruptos() {
        let mut created = goal();
        created.turns = 2;
        created.cost = 0.12;
        created.last_verdict = Some(GoalVerdict::Continue);
        assert_eq!(parse_goal(Some(&serialize_goal(&created))), Some(created));
        assert_eq!(parse_goal(Some("{no es json")), None);
        assert_eq!(
            parse_goal(Some(&serde_json::json!({ "text": "", "status": "active" }).to_string())),
            None
        );
        assert_eq!(
            parse_goal(Some(&serde_json::json!({ "text": "x", "status": "raro" }).to_string())),
            None
        );
        assert_eq!(parse_goal(None), None);
        assert_eq!(parse_goal(Some("")), None);
        assert_eq!(parse_goal(Some("null")), None);
        assert_eq!(parse_goal(Some("[]")), None);
    }

    #[test]
    fn parse_normaliza_valores_ausentes_o_invalidos() {
        let parsed = parse_goal(Some(
            &serde_json::json!({
                "text": "  objetivo  ",
                "status": "paused",
                "turns": -2,
                "maxTurns": 999,
                "cost": -1,
                "costBaseline": "x",
                "maxCost": "x",
                "tokens": { "input": 4.6, "output": -3 },
                "lastVerdict": "otro",
                "lastFingerprint": 42,
                "createdAt": 50
            })
            .to_string(),
        ))
        .unwrap();
        assert_eq!(parsed.text, "objetivo");
        assert_eq!(parsed.turns, 0);
        assert_eq!(parsed.max_turns, MAX_GOAL_TURNS);
        assert_eq!(parsed.cost, 0.0);
        assert_eq!(parsed.cost_baseline, 0.0);
        assert_eq!(parsed.max_cost, Some(0.0));
        assert_eq!(parsed.tokens, GoalTokens { input: 5, output: 0 });
        assert_eq!(parsed.last_verdict, None);
        assert_eq!(parsed.last_fingerprint, None);
        assert_eq!(parsed.created_at, 50);
        assert_eq!(parsed.updated_at, 50);
    }

    #[test]
    fn editar_conserva_progreso_y_reanudar_limpia_decision() {
        let mut base = goal();
        base.turns = 2;
        let edited = edit_goal(
            &base,
            &EditGoalInput {
                text: "nuevo criterio".into(),
                max_turns: 8.0,
                max_cost: Some(2.0),
                now: NOW + 5,
            },
        );
        assert_eq!(edited.text, "nuevo criterio");
        assert_eq!(edited.max_turns, 8);
        assert_eq!(edited.turns, 2);
        assert_eq!(edited.max_cost, Some(2.0));
        assert_eq!(edited.status, GoalStatus::Active);
        assert_eq!(pause_goal(&edited, NOW + 6).status, GoalStatus::Paused);
        let paused = pause_goal(&edited, NOW + 6);
        assert_eq!(pause_goal(&paused, NOW + 7), paused);

        let blocked = Goal {
            status: GoalStatus::Blocked,
            last_verdict: Some(GoalVerdict::Blocked),
            last_fingerprint: Some("f".into()),
            ..edited
        };
        let resumed = resume_goal(&blocked, NOW + 7);
        assert_eq!(resumed.status, GoalStatus::Active);
        assert_eq!(resumed.last_verdict, None);
        assert_eq!(resumed.last_fingerprint, None);

        let mut done = goal();
        done.status = GoalStatus::Done;
        assert_eq!(resume_goal(&done, NOW + 8), done);
    }

    #[test]
    fn editar_limpia_guarda_de_repeticion() {
        let mut base = goal();
        base.last_verdict = Some(GoalVerdict::Continue);
        base.last_fingerprint = Some("f".into());
        let edited = edit_goal(
            &base,
            &EditGoalInput {
                text: "otro".into(),
                max_turns: 5.0,
                max_cost: None,
                now: NOW + 2,
            },
        );
        assert_eq!(edited.last_verdict, None);
        assert_eq!(edited.last_fingerprint, None);
        assert_eq!(edited.max_cost, None);
    }

    #[test]
    fn is_goal_active_solo_para_activos() {
        assert!(is_goal_active(Some(&goal())));
        assert!(!is_goal_active(None));
        let mut paused = goal();
        paused.status = GoalStatus::Paused;
        assert!(!is_goal_active(Some(&paused)));
    }

    #[test]
    fn continuar_suma_turno_coste_y_pide_prompt() {
        let mut base = goal();
        base.cost_baseline = 0.5;
        let outcome = advance(
            &base,
            GoalAdvanceInput {
                session_cost: 0.8,
                decision: Some(decision(Some(GoalVerdict::Continue))),
                ..advance_input()
            },
        );
        match outcome.action {
            GoalAction::Continue { prompt } => {
                assert!(prompt.contains("deja los tests en verde"));
                assert!(prompt.contains("1 de 5 turnos"));
            }
            other => panic!("acción inesperada: {other:?}"),
        }
        assert_eq!(outcome.goal.status, GoalStatus::Active);
        assert_eq!(outcome.goal.turns, 1);
        assert_eq!(outcome.goal.cost, 0.3);
        assert_eq!(outcome.goal.last_verdict, Some(GoalVerdict::Continue));
        assert_eq!(
            outcome.goal.tokens,
            GoalTokens {
                input: 100,
                output: 20
            }
        );
    }

    #[test]
    fn cumplido_y_bloqueado_paran_con_su_estado() {
        let done = advance(
            &goal(),
            GoalAdvanceInput {
                decision: Some(decision(Some(GoalVerdict::Done))),
                ..advance_input()
            },
        );
        assert_eq!(done.goal.status, GoalStatus::Done);
        assert_eq!(
            done.action,
            GoalAction::Stop {
                reason: GoalStopReason::Done
            }
        );
        let blocked = advance(
            &goal(),
            GoalAdvanceInput {
                decision: Some(decision(Some(GoalVerdict::Blocked))),
                ..advance_input()
            },
        );
        assert_eq!(blocked.goal.status, GoalStatus::Blocked);
        assert_eq!(
            blocked.action,
            GoalAction::Stop {
                reason: GoalStopReason::Blocked
            }
        );
    }

    #[test]
    fn agota_turnos_y_coste_sin_pedir_otro_turno() {
        let mut base = goal();
        base.turns = 4;
        base.max_turns = 5;
        let turns = advance(&base, advance_input());
        assert_eq!(turns.goal.status, GoalStatus::Exhausted);
        assert_eq!(
            turns.action,
            GoalAction::Stop {
                reason: GoalStopReason::MaxTurns
            }
        );

        let mut cost_base = goal();
        cost_base.cost_baseline = 1.0;
        cost_base.max_cost = Some(0.5);
        let cost = advance(
            &cost_base,
            GoalAdvanceInput {
                session_cost: 1.6,
                ..advance_input()
            },
        );
        assert_eq!(cost.goal.status, GoalStatus::Exhausted);
        assert_eq!(
            cost.action,
            GoalAction::Stop {
                reason: GoalStopReason::MaxCost
            }
        );
        assert_eq!(goal_limit_reason(&cost.goal), Some(GoalLimitReason::MaxCost));
    }

    #[test]
    fn goal_limit_reason_por_turnos() {
        let mut base = goal();
        base.turns = 5;
        assert_eq!(goal_limit_reason(&base), Some(GoalLimitReason::MaxTurns));
        assert_eq!(GoalLimitReason::MaxTurns.as_str(), "max-turns");
        assert_eq!(goal_limit_reason(&goal()), None);
    }

    #[test]
    fn permiso_o_pregunta_pendiente_espera_sin_consumir_turno() {
        let outcome = advance(
            &goal(),
            GoalAdvanceInput {
                pending_request: true,
                ..advance_input()
            },
        );
        assert_eq!(
            outcome.action,
            GoalAction::Wait {
                reason: GoalWaitReason::PendingRequest
            }
        );
        assert_eq!(outcome.goal.turns, 0);
        assert_eq!(outcome.goal.status, GoalStatus::Active);
    }

    #[test]
    fn parada_manual_y_turno_fallido_pausan() {
        let stopped = advance(
            &goal(),
            GoalAdvanceInput {
                user_stopped: true,
                ..advance_input()
            },
        );
        assert_eq!(stopped.goal.status, GoalStatus::Paused);
        assert_eq!(
            stopped.action,
            GoalAction::Stop {
                reason: GoalStopReason::UserStopped
            }
        );
        let failed = advance(
            &goal(),
            GoalAdvanceInput {
                turn_failed: true,
                decision: None,
                ..advance_input()
            },
        );
        assert_eq!(failed.goal.status, GoalStatus::Paused);
        assert_eq!(
            failed.action,
            GoalAction::Stop {
                reason: GoalStopReason::TurnFailed
            }
        );
    }

    #[test]
    fn decision_repetida_con_misma_conversacion_bloquea() {
        let first = advance(
            &goal(),
            GoalAdvanceInput {
                fingerprint: "misma".into(),
                ..advance_input()
            },
        );
        assert!(matches!(first.action, GoalAction::Continue { .. }));
        let repeated = advance(
            &first.goal,
            GoalAdvanceInput {
                fingerprint: "misma".into(),
                ..advance_input()
            },
        );
        assert_eq!(repeated.goal.status, GoalStatus::Blocked);
        assert_eq!(
            repeated.action,
            GoalAction::Stop {
                reason: GoalStopReason::RepeatedDecision
            }
        );
        let progressed = advance(
            &first.goal,
            GoalAdvanceInput {
                fingerprint: "otra".into(),
                ..advance_input()
            },
        );
        assert!(matches!(progressed.action, GoalAction::Continue { .. }));
    }

    #[test]
    fn sin_decision_valida_pausa() {
        let outcome = advance(
            &goal(),
            GoalAdvanceInput {
                decision: Some(GoalDecisionResult {
                    verdict: None,
                    confidence: None,
                    cost: 0.0,
                    tokens: GoalTokens::default(),
                    error: Some("modelo caído".into()),
                }),
                ..advance_input()
            },
        );
        assert_eq!(outcome.goal.status, GoalStatus::Paused);
        assert_eq!(
            outcome.action,
            GoalAction::Stop {
                reason: GoalStopReason::NoDecision
            }
        );

        let none = advance(
            &goal(),
            GoalAdvanceInput {
                decision: None,
                ..advance_input()
            },
        );
        assert_eq!(
            none.action,
            GoalAction::Stop {
                reason: GoalStopReason::NoDecision
            }
        );
    }

    #[test]
    fn inactivo_no_hace_nada() {
        let mut paused = goal();
        paused.status = GoalStatus::Paused;
        let outcome = advance(&paused, advance_input());
        assert_eq!(outcome.goal, paused);
        assert_eq!(
            outcome.action,
            GoalAction::Wait {
                reason: GoalWaitReason::Inactive
            }
        );
    }

    #[test]
    fn peticion_incluye_objetivo_modelo_y_tres_opciones() {
        let mut base = goal();
        base.turns = 2;
        let request = goal_decision_request(
            &base,
            &[],
            GoalRequestModel {
                provider_id: "opencode".into(),
                id: "jev".into(),
                variant: None,
            },
            12_000,
        );
        assert_eq!(request.model.provider_id, "opencode");
        assert_eq!(request.model.id, "jev");
        assert_eq!(request.questions[0].name, "goal_state");
        assert_eq!(
            request.questions[0]
                .choices
                .iter()
                .map(|choice| choice.value)
                .collect::<Vec<_>>(),
            vec![
                GoalVerdict::Continue,
                GoalVerdict::Done,
                GoalVerdict::Blocked
            ]
        );
        assert!(request.input[0].text.contains("deja los tests en verde"));
        assert!(request.input[0].text.contains("(sin mensajes todavía)"));
    }

    #[test]
    fn peticion_recorta_por_caracteres_conservando_lo_mas_reciente() {
        let messages = vec![
            GoalMessage {
                id: "u1".into(),
                role: ChatRole::User,
                text: "antiguo ".repeat(200),
            },
            GoalMessage {
                id: "a1".into(),
                role: ChatRole::Assistant,
                text: "reciente ok".into(),
            },
        ];
        let request = goal_decision_request(
            &goal(),
            &messages,
            GoalRequestModel {
                provider_id: "p".into(),
                id: "m".into(),
                variant: None,
            },
            700,
        );
        let text = &request.input[0].text;
        assert!(text.chars().count() <= 700 + 200);
        assert!(text.contains("reciente ok"));
        assert!(text.contains("[agente]"));
    }

    #[test]
    fn elige_solo_modelo_con_capacidad_de_decision() {
        let models = vec![
            DecisionModelCandidate {
                provider_id: "p".into(),
                id: "chat".into(),
                kind: Some("chat".into()),
                enabled: None,
            },
            DecisionModelCandidate {
                provider_id: "p".into(),
                id: "off".into(),
                kind: Some("decision".into()),
                enabled: Some(false),
            },
            DecisionModelCandidate {
                provider_id: "p".into(),
                id: "dec".into(),
                kind: Some("decision".into()),
                enabled: Some(true),
            },
        ];
        assert_eq!(
            pick_decision_model(&models),
            Some(ModelRef {
                provider_id: "p".into(),
                id: "dec".into()
            })
        );
        assert_eq!(pick_decision_model(&[]), None);
    }

    #[test]
    fn huella_cambia_cuando_entra_mensaje_nuevo() {
        let one = conversation_fingerprint(&[GoalMessage {
            id: "a".into(),
            role: ChatRole::Assistant,
            text: "hola".into(),
        }]);
        let two = conversation_fingerprint(&[
            GoalMessage {
                id: "a".into(),
                role: ChatRole::Assistant,
                text: "hola".into(),
            },
            GoalMessage {
                id: "b".into(),
                role: ChatRole::User,
                text: "sigue".into(),
            },
        ]);
        assert_ne!(two, one);
        assert_eq!(conversation_fingerprint(&[]), "0|");
    }

    #[test]
    fn describe_aviso_de_cada_parada() {
        assert_eq!(
            describe_goal_stop(&goal(), GoalStopReason::Done).title,
            "Objetivo cumplido"
        );
        let mut costly = goal();
        costly.cost = 0.4;
        assert!(
            describe_goal_stop(&costly, GoalStopReason::MaxCost)
                .body
                .contains("$0.400")
        );
        assert_eq!(
            describe_goal_stop(&goal(), GoalStopReason::PendingRequest).title,
            "Objetivo"
        );
        assert_eq!(
            describe_goal_stop(&goal(), GoalStopReason::Inactive).title,
            "Objetivo"
        );
        assert_eq!(
            describe_goal_stop(&goal(), GoalStopReason::Blocked).title,
            "Objetivo bloqueado"
        );
        assert_eq!(
            describe_goal_stop(&goal(), GoalStopReason::MaxTurns).title,
            "Objetivo agotado"
        );
        assert_eq!(
            describe_goal_stop(&goal(), GoalStopReason::RepeatedDecision).title,
            "Objetivo detenido"
        );
        assert_eq!(
            describe_goal_stop(&goal(), GoalStopReason::TurnFailed).title,
            "Objetivo pausado"
        );
        assert_eq!(
            describe_goal_stop(&goal(), GoalStopReason::UserStopped).title,
            "Objetivo pausado"
        );
        assert_eq!(
            describe_goal_stop(&goal(), GoalStopReason::NoDecision).title,
            "Objetivo pausado"
        );
    }
}
