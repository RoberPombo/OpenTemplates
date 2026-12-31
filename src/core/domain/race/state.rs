//! Máquina de estados de una carrera multi-run: creación, transiciones de cada
//! corrida, eventos del servidor y derivados (totales, duración, limpieza).
//! Portado de `OpenConfApp/src/domain/race/state.ts`.
//!
//! Una corrida termina por evento del servidor (`session.idle`,
//! `session.execution.*`); el hook solo aporta I/O y datos (coste, cambios,
//! resumen). Elegir ganadora no borra nada por sí solo: devuelve la carrera con
//! la marca y el hook se encarga de cerrar y limpiar las perdedoras.

use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MIN_RACE_RUNS: usize = 2;
pub const MAX_RACE_RUNS: usize = 5;

/// Modelo ya resuelto para una corrida (no depende del catálogo al persistir).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaceModelRef {
    pub key: String,
    #[serde(rename = "providerID")]
    pub provider_id: String,
    pub id: String,
    pub name: String,
}

pub type RaceModelChoice = RaceModelRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RaceStatus {
    Running,
    Finished,
    Settled,
}

impl RaceStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "running" => Some(Self::Running),
            "finished" => Some(Self::Finished),
            "settled" => Some(Self::Settled),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Finished => "finished",
            Self::Settled => "settled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RaceRunStatus {
    Preparing,
    Running,
    Waiting,
    Succeeded,
    Failed,
    Discarded,
    Winner,
}

impl RaceRunStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "preparing" => Some(Self::Preparing),
            "running" => Some(Self::Running),
            "waiting" => Some(Self::Waiting),
            "succeeded" => Some(Self::Succeeded),
            "failed" => Some(Self::Failed),
            "discarded" => Some(Self::Discarded),
            "winner" => Some(Self::Winner),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Preparing => "preparing",
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Discarded => "discarded",
            Self::Winner => "winner",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RaceRunWaiting {
    Permission,
    Form,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaceRunTokens {
    #[serde(default)]
    pub input: i64,
    #[serde(default)]
    pub output: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaceRunChanges {
    #[serde(default)]
    pub files: i64,
    #[serde(default)]
    pub additions: i64,
    #[serde(default)]
    pub deletions: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaceRun {
    pub id: String,
    pub model: RaceModelRef,
    pub status: RaceRunStatus,
    /// Carpeta donde corre la sesión (worktree propio o la del workspace).
    #[serde(default)]
    pub directory: String,
    /// Ruta del worktree creado para esta corrida, si se pidieron worktrees.
    #[serde(default)]
    pub worktree: Option<String>,
    /// Rama base de la que sale el worktree (informativa).
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub cleanup_error: Option<String>,
    #[serde(default)]
    pub cost: f64,
    #[serde(default)]
    pub tokens: RaceRunTokens,
    #[serde(default)]
    pub changes: Option<RaceRunChanges>,
    /// Último mensaje del agente, recortado para la tarjeta de comparación.
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub waiting_for: Option<RaceRunWaiting>,
    #[serde(default)]
    pub started_at: Option<i64>,
    #[serde(default)]
    pub ended_at: Option<i64>,
    #[serde(default)]
    pub cleaned_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RaceMergeStatus {
    Merged,
    Empty,
    Conflict,
    Failed,
}

impl RaceMergeStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "merged" => Some(Self::Merged),
            "empty" => Some(Self::Empty),
            "conflict" => Some(Self::Conflict),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Merged => "merged",
            Self::Empty => "empty",
            Self::Conflict => "conflict",
            Self::Failed => "failed",
        }
    }
}

/// Resultado de aplicar al workspace los cambios de la corrida ganadora. Se
/// guarda con la carrera para que la UI lo muestre al reabrir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaceMerge {
    pub run_id: String,
    pub status: RaceMergeStatus,
    #[serde(default)]
    pub files: i64,
    #[serde(default)]
    pub additions: i64,
    #[serde(default)]
    pub deletions: i64,
    #[serde(default)]
    pub conflicts: Vec<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaceMergeOutcome {
    pub status: RaceMergeStatus,
    pub files: i64,
    pub additions: i64,
    pub deletions: i64,
    pub conflicts: Vec<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Race {
    pub id: String,
    pub workspace_id: String,
    pub prompt: String,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub use_worktrees: bool,
    pub status: RaceStatus,
    pub runs: Vec<RaceRun>,
    #[serde(default)]
    pub winner_run_id: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    /// Identificador del arranque de la app que creó la carrera.
    #[serde(default)]
    pub boot_id: Option<String>,
    #[serde(default)]
    pub merge: Option<RaceMerge>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CreateRaceInput {
    pub id: String,
    pub workspace_id: String,
    pub prompt: String,
    pub agent: Option<String>,
    pub use_worktrees: bool,
    pub boot_id: Option<String>,
    pub models: Vec<RaceModelChoice>,
    pub base_directory: String,
    pub base_branch: Option<String>,
    pub now: Option<i64>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

pub fn is_active_run(run: &RaceRun) -> bool {
    matches!(
        run.status,
        RaceRunStatus::Preparing | RaceRunStatus::Running | RaceRunStatus::Waiting
    )
}

pub fn race_is_live(race: &Race) -> bool {
    race.runs.iter().any(is_active_run)
}

/// Una corrida ya no depende del servidor: se puede cerrar y limpiar.
pub fn run_is_finished(run: &RaceRun) -> bool {
    matches!(
        run.status,
        RaceRunStatus::Succeeded
            | RaceRunStatus::Failed
            | RaceRunStatus::Discarded
            | RaceRunStatus::Winner
    )
}

pub fn can_choose_winner(run: &RaceRun) -> bool {
    run.status == RaceRunStatus::Succeeded
}

fn has_winner_id(race: &Race) -> bool {
    race.winner_run_id
        .as_deref()
        .is_some_and(|id| !id.is_empty())
}

pub fn race_status(race: &Race) -> RaceStatus {
    if has_winner_id(race) {
        return RaceStatus::Settled;
    }
    if race_is_live(race) {
        RaceStatus::Running
    } else {
        RaceStatus::Finished
    }
}

pub fn create_race(input: CreateRaceInput) -> Result<Race, String> {
    let prompt = input.prompt.trim().to_string();
    if prompt.is_empty() {
        return Err("El encargo no puede estar vacío.".to_string());
    }
    if input.models.len() < MIN_RACE_RUNS {
        return Err(format!("Elige al menos {MIN_RACE_RUNS} modelos."));
    }
    if input.models.len() > MAX_RACE_RUNS {
        return Err(format!("Como mucho {MAX_RACE_RUNS} modelos por arena."));
    }
    let keys: HashSet<&str> = input.models.iter().map(|model| model.key.as_str()).collect();
    if keys.len() != input.models.len() {
        return Err("Hay modelos repetidos en la arena.".to_string());
    }
    let now = input.now.unwrap_or_else(now_ms);
    let runs = input
        .models
        .iter()
        .enumerate()
        .map(|(index, model)| RaceRun {
            id: format!("{}-run-{}", input.id, index + 1),
            model: model.clone(),
            status: RaceRunStatus::Preparing,
            directory: input.base_directory.clone(),
            worktree: None,
            branch: input.base_branch.clone(),
            session_id: None,
            error: None,
            cleanup_error: None,
            cost: 0.0,
            tokens: RaceRunTokens::default(),
            changes: None,
            summary: None,
            waiting_for: None,
            started_at: None,
            ended_at: None,
            cleaned_at: None,
        })
        .collect();
    Ok(Race {
        id: input.id,
        workspace_id: input.workspace_id,
        prompt,
        agent: input.agent,
        use_worktrees: input.use_worktrees,
        status: RaceStatus::Running,
        runs,
        winner_run_id: None,
        created_at: now,
        updated_at: now,
        boot_id: input.boot_id,
        merge: None,
    })
}

fn update_run<F>(race: &Race, run_id: &str, update: F) -> Race
where
    F: Fn(&RaceRun) -> Option<RaceRun>,
{
    let mut changed = false;
    let runs = race
        .runs
        .iter()
        .map(|run| {
            if run.id != run_id {
                return run.clone();
            }
            match update(run) {
                Some(next) => {
                    changed = true;
                    next
                }
                None => run.clone(),
            }
        })
        .collect();
    if !changed {
        return race.clone();
    }
    Race {
        runs,
        updated_at: now_ms(),
        ..race.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrepareRunPatch {
    pub directory: String,
    pub worktree: Option<String>,
}

/// La corrida ya tiene worktree (o confirma que comparte carpeta).
pub fn prepare_run(race: &Race, run_id: &str, patch: PrepareRunPatch) -> Race {
    update_run(race, run_id, |run| {
        if matches!(
            run.status,
            RaceRunStatus::Discarded | RaceRunStatus::Winner
        ) {
            return None;
        }
        if run.directory == patch.directory && run.worktree == patch.worktree {
            return None;
        }
        let mut next = run.clone();
        next.directory = patch.directory.clone();
        next.worktree = patch.worktree.clone();
        Some(next)
    })
}

/// Sesión creada: desde aquí se sigue la corrida por sus eventos.
pub fn start_run(race: &Race, run_id: &str, session_id: &str, at: i64) -> Race {
    update_run(race, run_id, |run| {
        if matches!(
            run.status,
            RaceRunStatus::Discarded | RaceRunStatus::Winner
        ) {
            return None;
        }
        if run.session_id.as_deref() == Some(session_id)
            && run.status == RaceRunStatus::Running
            && run.started_at.is_some()
        {
            return None;
        }
        let mut next = run.clone();
        next.session_id = Some(session_id.to_string());
        next.status = RaceRunStatus::Running;
        next.started_at = Some(run.started_at.unwrap_or(at));
        next.ended_at = None;
        next.error = None;
        Some(next)
    })
}

pub fn fail_run(race: &Race, run_id: &str, error: &str, at: i64) -> Race {
    update_run(race, run_id, |run| {
        if matches!(
            run.status,
            RaceRunStatus::Discarded | RaceRunStatus::Winner
        ) {
            return None;
        }
        if run.status == RaceRunStatus::Failed && run.error.as_deref() == Some(error) {
            return None;
        }
        let mut next = run.clone();
        next.status = RaceRunStatus::Failed;
        next.error = Some(error.to_string());
        next.ended_at = Some(run.ended_at.unwrap_or(at));
        next.waiting_for = None;
        Some(next)
    })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FinishRunInput {
    pub cost: Option<f64>,
    pub tokens: Option<RaceRunTokens>,
    /// `None` = campo ausente; `Some(None)` = `null`; `Some(Some(..))` = valor.
    pub changes: Option<Option<RaceRunChanges>>,
    /// `None` = campo ausente; `Some(None)` = `null`; `Some(Some(..))` = valor.
    pub summary: Option<Option<String>>,
}

fn apply_finish_input(run: &mut RaceRun, input: &FinishRunInput) {
    if let Some(cost) = input.cost {
        run.cost = cost;
    }
    if let Some(tokens) = &input.tokens {
        run.tokens = tokens.clone();
    }
    if let Some(changes) = &input.changes {
        run.changes = changes.clone();
    }
    if let Some(summary) = &input.summary {
        run.summary = summary.clone();
    }
}

/// Datos de consumo y resultado que llegan después del evento de fin.
pub fn set_run_details(race: &Race, run_id: &str, input: &FinishRunInput) -> Race {
    update_run(race, run_id, |run| {
        let mut next = run.clone();
        apply_finish_input(&mut next, input);
        Some(next)
    })
}

/// Fin correcto: coste, tokens, cambios y resumen ya resueltos por el hook.
pub fn finish_run(race: &Race, run_id: &str, input: &FinishRunInput, at: i64) -> Race {
    update_run(race, run_id, |run| {
        if matches!(
            run.status,
            RaceRunStatus::Discarded | RaceRunStatus::Winner
        ) {
            return None;
        }
        let mut next = run.clone();
        next.status = RaceRunStatus::Succeeded;
        next.error = None;
        next.waiting_for = None;
        apply_finish_input(&mut next, input);
        next.ended_at = Some(run.ended_at.unwrap_or(at));
        Some(next)
    })
}

/// El agente espera una aprobación o una respuesta: se atiende desde el chat.
pub fn wait_run(race: &Race, run_id: &str, waiting_for: RaceRunWaiting) -> Race {
    update_run(race, run_id, |run| {
        if !matches!(
            run.status,
            RaceRunStatus::Running | RaceRunStatus::Waiting
        ) {
            return None;
        }
        if run.status == RaceRunStatus::Waiting && run.waiting_for == Some(waiting_for) {
            return None;
        }
        let mut next = run.clone();
        next.status = RaceRunStatus::Waiting;
        next.waiting_for = Some(waiting_for);
        Some(next)
    })
}

/// Se respondió el permiso o formulario; la corrida vuelve a ejecutar.
pub fn resume_run(race: &Race, run_id: &str) -> Race {
    update_run(race, run_id, |run| {
        if run.status == RaceRunStatus::Waiting {
            let mut next = run.clone();
            next.status = RaceRunStatus::Running;
            next.waiting_for = None;
            return Some(next);
        }
        if run.waiting_for.is_none() {
            return None;
        }
        let mut next = run.clone();
        next.waiting_for = None;
        Some(next)
    })
}

/// Marca la ganadora. Solo una corrida con éxito puede ganar. Las demás se
/// dejan como están (su estado cuenta lo que pasó) y el hook las limpia.
pub fn choose_winner(race: &Race, run_id: &str, at: i64) -> Race {
    let Some(run) = race.runs.iter().find(|item| item.id == run_id) else {
        return race.clone();
    };
    if !can_choose_winner(run) {
        return race.clone();
    }
    let runs = race
        .runs
        .iter()
        .map(|item| {
            if item.id != run_id {
                return item.clone();
            }
            let mut next = item.clone();
            next.status = RaceRunStatus::Winner;
            next.waiting_for = None;
            next.ended_at = Some(item.ended_at.unwrap_or(at));
            next
        })
        .collect();
    Race {
        winner_run_id: Some(run_id.to_string()),
        status: RaceStatus::Settled,
        updated_at: at,
        runs,
        ..race.clone()
    }
}

pub fn winner_run(race: &Race) -> Option<&RaceRun> {
    let winner_id = race.winner_run_id.as_deref()?;
    race.runs.iter().find(|run| run.id == winner_id)
}

/// Ganadora que todavía puede fusionarse: tiene worktree propio y la fusión no
/// terminó bien. Sin worktree los cambios ya están en la carpeta compartida.
pub fn mergeable_winner(race: &Race) -> Option<&RaceRun> {
    let run = winner_run(race)?;
    run.worktree.as_ref()?;
    if matches!(
        race.merge.as_ref().map(|merge| merge.status),
        Some(RaceMergeStatus::Merged | RaceMergeStatus::Empty)
    ) {
        return None;
    }
    Some(run)
}

/// Guarda el resultado de la fusión de la ganadora.
pub fn record_merge(race: &Race, outcome: RaceMergeOutcome, at: i64) -> Race {
    let Some(run) = winner_run(race) else {
        return race.clone();
    };
    if matches!(
        race.merge.as_ref().map(|merge| merge.status),
        Some(RaceMergeStatus::Merged | RaceMergeStatus::Empty)
    ) {
        return race.clone();
    }
    Race {
        merge: Some(RaceMerge {
            run_id: run.id.clone(),
            status: outcome.status,
            files: outcome.files.max(0),
            additions: outcome.additions.max(0),
            deletions: outcome.deletions.max(0),
            conflicts: outcome.conflicts,
            message: outcome.message,
            at,
        }),
        updated_at: at,
        ..race.clone()
    }
}

/// Descarta una corrida concreta (no la ganadora).
pub fn discard_run(race: &Race, run_id: &str, at: i64) -> Race {
    if race.winner_run_id.as_deref() == Some(run_id) {
        return race.clone();
    }
    update_run(race, run_id, |run| {
        if run.status == RaceRunStatus::Discarded {
            return None;
        }
        let mut next = run.clone();
        next.status = RaceRunStatus::Discarded;
        next.waiting_for = None;
        next.ended_at = Some(run.ended_at.unwrap_or(at));
        Some(next)
    })
}

pub fn mark_cleaned(race: &Race, run_id: &str, error: Option<String>, at: i64) -> Race {
    update_run(race, run_id, |run| {
        let mut next = run.clone();
        next.cleaned_at = Some(at);
        next.cleanup_error = error.clone();
        Some(next)
    })
}

/// Corridas con recursos que liberar: sesión abierta o worktree, sin limpiar.
pub fn runs_needing_cleanup(race: &Race) -> Vec<&RaceRun> {
    race.runs
        .iter()
        .filter(|run| {
            race.winner_run_id.as_deref() != Some(run.id.as_str())
                && run.cleaned_at.is_none()
                && (run.worktree.is_some() || run.session_id.is_some())
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaceTotals {
    #[serde(default)]
    pub cost: f64,
    #[serde(default)]
    pub tokens: RaceRunTokens,
    #[serde(default)]
    pub files: i64,
    #[serde(default)]
    pub additions: i64,
    #[serde(default)]
    pub deletions: i64,
    #[serde(default)]
    pub finished: i64,
    #[serde(default)]
    pub total: i64,
}

pub fn race_totals(race: &Race) -> RaceTotals {
    let mut totals = RaceTotals {
        total: race.runs.len() as i64,
        ..RaceTotals::default()
    };
    for run in &race.runs {
        totals.cost += run.cost;
        totals.tokens.input += run.tokens.input;
        totals.tokens.output += run.tokens.output;
        if let Some(changes) = &run.changes {
            totals.files += changes.files;
            totals.additions += changes.additions;
            totals.deletions += changes.deletions;
        }
        if run_is_finished(run) {
            totals.finished += 1;
        }
    }
    totals
}

pub fn run_duration(run: &RaceRun) -> i64 {
    let Some(started_at) = run.started_at else {
        return 0;
    };
    let ended_at = run.ended_at.unwrap_or_else(now_ms);
    (ended_at - started_at).max(0)
}

/// Nombre de carpeta/rama de una corrida; el servidor lo usa bajo la raíz.
pub fn worktree_run_name(race_id: &str, index: usize) -> String {
    let lower = race_id.to_lowercase();
    let mut base = String::new();
    let mut last_dash = false;
    for ch in lower.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            base.push(ch);
            last_dash = false;
        } else if !base.is_empty() && !last_dash {
            base.push('-');
            last_dash = true;
        }
    }
    let base = base.trim_matches('-');
    format!("{}-{}", if base.is_empty() { "carrera" } else { base }, index + 1)
}

/// Ruta que devolverá `worktree.create` cuando se le pasa la carpeta padre y el
/// nombre de la corrida. Coincide con la que usa el servidor (padre/nombre).
pub fn expected_run_directory(parent: &str, race_id: &str, index: usize) -> String {
    let parent = parent.strip_suffix('/').unwrap_or(parent);
    format!("{parent}/{}", worktree_run_name(race_id, index))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRef {
    pub id: String,
    pub canonical: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectIdInput {
    pub project_path: String,
    pub repo_path: Option<String>,
}

fn normalize_project_path(value: &str) -> &str {
    value.strip_suffix('/').unwrap_or(value)
}

/// Proyecto de opencode al que pertenece el workspace. El canonical del proyecto
/// es el checkout principal, así que también vale para workspaces en worktree.
pub fn project_id_for(projects: &[ProjectRef], input: &ProjectIdInput) -> Option<String> {
    let project_path = normalize_project_path(&input.project_path);
    let repo_path = input
        .repo_path
        .as_deref()
        .map(normalize_project_path);

    let exact = repo_path
        .and_then(|repo| {
            projects
                .iter()
                .find(|project| normalize_project_path(&project.canonical) == repo)
        })
        .or_else(|| {
            projects
                .iter()
                .find(|project| normalize_project_path(&project.canonical) == project_path)
        });
    if let Some(project) = exact {
        return Some(project.id.clone());
    }

    let inside = projects.iter().find(|project| {
        let canonical = normalize_project_path(&project.canonical);
        project_path == canonical
            || project_path.starts_with(&format!("{canonical}/"))
            || repo_path.is_some_and(|repo| {
                repo == canonical || repo.starts_with(&format!("{canonical}/"))
            })
    });
    if let Some(project) = inside {
        return Some(project.id.clone());
    }
    if projects.len() == 1 {
        return Some(projects[0].id.clone());
    }
    None
}

/// Resumen de la corrida; compartido con las delegaciones.
pub use crate::core::domain::chat::summary::run_summary_from_messages;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RaceEvent {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub data: Value,
}

impl RaceEvent {
    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            data: Value::Null,
        }
    }

    pub fn with_data(kind: impl Into<String>, data: Value) -> Self {
        Self {
            kind: kind.into(),
            data,
        }
    }
}

/// Eventos que cambian el estado de una corrida; el resto se ignora.
pub fn apply_race_event(race: &Race, event: &RaceEvent, at: i64) -> Race {
    let Some(session_id) = event
        .data
        .get("sessionID")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
    else {
        return race.clone();
    };
    let Some(run) = race
        .runs
        .iter()
        .find(|item| item.session_id.as_deref() == Some(session_id))
    else {
        return race.clone();
    };
    let run_id = run.id.clone();

    match event.kind.as_str() {
        "session.execution.started" => {
            if !matches!(
                run.status,
                RaceRunStatus::Preparing | RaceRunStatus::Running | RaceRunStatus::Waiting
            ) {
                return race.clone();
            }
            if run.status == RaceRunStatus::Running {
                return race.clone();
            }
            start_run(race, &run_id, session_id, at)
        }
        "session.idle" | "session.execution.succeeded" => {
            // Solo cierra una corrida que llegó a ejecutar; un idle previo al
            // prompt no debe darla por terminada.
            if !matches!(
                run.status,
                RaceRunStatus::Running | RaceRunStatus::Waiting
            ) {
                return race.clone();
            }
            finish_run(race, &run_id, &FinishRunInput::default(), at)
        }
        "session.execution.failed" => {
            if !matches!(
                run.status,
                RaceRunStatus::Running | RaceRunStatus::Waiting
            ) {
                return race.clone();
            }
            let error = event.data.get("error");
            let message = error
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .or_else(|| {
                    error
                        .and_then(|error| error.get("name"))
                        .and_then(Value::as_str)
                })
                .unwrap_or("La ejecución falló");
            fail_run(race, &run_id, message, at)
        }
        "session.execution.interrupted" => {
            if !matches!(
                run.status,
                RaceRunStatus::Running | RaceRunStatus::Waiting
            ) {
                return race.clone();
            }
            fail_run(race, &run_id, "La ejecución se interrumpió", at)
        }
        "permission.asked" => wait_run(race, &run_id, RaceRunWaiting::Permission),
        "form.created" => wait_run(race, &run_id, RaceRunWaiting::Form),
        "permission.replied" | "form.replied" | "form.cancelled" => resume_run(race, &run_id),
        _ => race.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::chat::messages::RawSessionMessage;
    use crate::core::domain::race::test_support::{
        finished_race, input_with, make_race, model, models, with_session,
    };
    use crate::core::domain::chat::summary::DEFAULT_SUMMARY_MAX_LENGTH;
    use serde_json::json;

    fn event(kind: &str, data: Value) -> RaceEvent {
        RaceEvent::with_data(kind, data)
    }

    #[test]
    fn creacion_exige_encargo_y_de_dos_a_cinco_modelos_sin_repetir() {
        assert_eq!(
            create_race(input_with(|input| input.prompt = "   ".into())),
            Err("El encargo no puede estar vacío.".into())
        );
        assert_eq!(
            create_race(input_with(|input| input.models = vec![model(
                "anthropic/claude",
                "anthropic",
                "claude",
                "Claude"
            )])),
            Err("Elige al menos 2 modelos.".into())
        );
        let catalog = models();
        assert_eq!(
            create_race(input_with(|input| input.models = vec![
                catalog[0].clone(),
                catalog[1].clone(),
                catalog[2].clone(),
                catalog[0].clone(),
                catalog[1].clone(),
            ])),
            Err("Hay modelos repetidos en la arena.".into())
        );
        assert_eq!(
            create_race(input_with(|input| {
                input.models = (0..6)
                    .map(|index| RaceModelRef {
                        key: format!("m{index}"),
                        ..catalog[0].clone()
                    })
                    .collect()
            })),
            Err("Como mucho 5 modelos por arena.".into())
        );
    }

    #[test]
    fn crea_una_corrida_por_modelo_preparada_y_sin_sesion() {
        let race = make_race();
        assert_eq!(race.runs.len(), 2);
        assert_eq!(
            race.runs.iter().map(|run| run.id.as_str()).collect::<Vec<_>>(),
            vec!["race-1-run-1", "race-1-run-2"]
        );
        assert!(
            race.runs
                .iter()
                .all(|run| run.status == RaceRunStatus::Preparing)
        );
        assert!(race.runs.iter().all(|run| run.directory == "/repo"));
        assert!(
            race.runs
                .iter()
                .all(|run| run.branch.as_deref() == Some("main"))
        );
        assert_eq!(race.status, RaceStatus::Running);
        assert_eq!(race.merge, None);
        assert!(race_is_live(&race));
    }

    #[test]
    fn nombre_y_ruta_esperada_del_worktree_por_corrida() {
        assert_eq!(worktree_run_name("Race-1", 0), "race-1-1");
        assert_eq!(worktree_run_name("  ", 4), "carrera-5");
        assert_eq!(
            expected_run_directory("/wt/repo/", "race-1", 1),
            "/wt/repo/race-1-2"
        );
    }

    #[test]
    fn preparar_arrancar_y_terminar_con_datos_de_consumo() {
        let mut race = make_race();
        let run_id = race.runs[0].id.clone();
        race = prepare_run(
            &race,
            &run_id,
            PrepareRunPatch {
                directory: "/wt/a".into(),
                worktree: Some("/wt/a".into()),
            },
        );
        race = start_run(&race, &run_id, "ses-1", 2000);
        let run = &race.runs[0];
        assert_eq!(run.status, RaceRunStatus::Running);
        assert_eq!(run.directory, "/wt/a");
        assert_eq!(run.worktree.as_deref(), Some("/wt/a"));
        assert_eq!(run.session_id.as_deref(), Some("ses-1"));
        assert_eq!(run.started_at, Some(2000));

        race = finish_run(
            &race,
            &run_id,
            &FinishRunInput {
                cost: Some(0.42),
                tokens: Some(RaceRunTokens {
                    input: 1000,
                    output: 500,
                }),
                changes: Some(Some(RaceRunChanges {
                    files: 3,
                    additions: 10,
                    deletions: 2,
                })),
                summary: Some(Some("Listo".into())),
            },
            4000,
        );
        let run = &race.runs[0];
        assert_eq!(run.status, RaceRunStatus::Succeeded);
        assert_eq!(run.cost, 0.42);
        assert_eq!(
            run.tokens,
            RaceRunTokens {
                input: 1000,
                output: 500
            }
        );
        assert_eq!(
            run.changes,
            Some(RaceRunChanges {
                files: 3,
                additions: 10,
                deletions: 2
            })
        );
        assert_eq!(run.summary.as_deref(), Some("Listo"));
        assert_eq!(run.ended_at, Some(4000));
        assert_eq!(run_duration(run), 2000);
        assert!(can_choose_winner(run));
    }

    #[test]
    fn un_fallo_no_altera_las_demas_corridas() {
        let mut race = with_session(&make_race(), 0, "ses-a");
        race = with_session(&race, 1, "ses-b");
        let run_id = race.runs[0].id.clone();
        race = fail_run(&race, &run_id, "boom", 3000);
        assert_eq!(race.runs[0].status, RaceRunStatus::Failed);
        assert_eq!(race.runs[0].error.as_deref(), Some("boom"));
        assert_eq!(race.runs[1].status, RaceRunStatus::Running);
        assert_eq!(race.runs[1].session_id.as_deref(), Some("ses-b"));
    }

    #[test]
    fn los_datos_de_consumo_llegan_despues_del_fin_sin_cambiar_el_estado() {
        let mut race = with_session(&make_race(), 0, "ses-1");
        let run_id = race.runs[0].id.clone();
        race = finish_run(&race, &run_id, &FinishRunInput::default(), 3000);
        race = set_run_details(
            &race,
            &run_id,
            &FinishRunInput {
                cost: Some(0.1),
                tokens: Some(RaceRunTokens {
                    input: 5,
                    output: 6,
                }),
                summary: Some(Some("hecho".into())),
                ..Default::default()
            },
        );
        assert_eq!(race.runs[0].status, RaceRunStatus::Succeeded);
        assert_eq!(race.runs[0].cost, 0.1);
        assert_eq!(race.runs[0].summary.as_deref(), Some("hecho"));
    }

    #[test]
    fn ignora_el_idle_anterior_al_arranque_de_la_corrida() {
        let race = with_session(&make_race(), 0, "ses-1");
        let idle = apply_race_event(
            &race,
            &event("session.idle", json!({ "sessionID": "ses-1" })),
            3000,
        );
        assert_eq!(idle.runs[0].status, RaceRunStatus::Succeeded);
    }

    #[test]
    fn idle_con_sesion_preparada_no_la_cierra() {
        let race = make_race();
        let prepared = prepare_run(
            &race,
            &race.runs[0].id,
            PrepareRunPatch {
                directory: "/wt".into(),
                worktree: Some("/wt".into()),
            },
        );
        let mut updated = prepared;
        updated.runs[0].session_id = Some("ses-1".into());
        let idle = apply_race_event(
            &updated,
            &event("session.idle", json!({ "sessionID": "ses-1" })),
            3000,
        );
        assert_eq!(idle.runs[0].status, RaceRunStatus::Preparing);
    }

    #[test]
    fn started_failed_waiting_y_replied() {
        let mut race = with_session(&make_race(), 0, "ses-1");
        race = apply_race_event(
            &race,
            &event("session.execution.started", json!({ "sessionID": "ses-1" })),
            3000,
        );
        assert_eq!(race.runs[0].status, RaceRunStatus::Running);

        race = apply_race_event(
            &race,
            &event("permission.asked", json!({ "sessionID": "ses-1" })),
            3100,
        );
        assert_eq!(race.runs[0].status, RaceRunStatus::Waiting);
        assert_eq!(
            race.runs[0].waiting_for,
            Some(RaceRunWaiting::Permission)
        );

        race = apply_race_event(
            &race,
            &event("permission.replied", json!({ "sessionID": "ses-1" })),
            3200,
        );
        assert_eq!(race.runs[0].status, RaceRunStatus::Running);
        assert_eq!(race.runs[0].waiting_for, None);

        race = apply_race_event(
            &race,
            &event(
                "session.execution.failed",
                json!({
                    "sessionID": "ses-1",
                    "error": { "message": "sin cuota" }
                }),
            ),
            3300,
        );
        assert_eq!(race.runs[0].status, RaceRunStatus::Failed);
        assert_eq!(race.runs[0].error.as_deref(), Some("sin cuota"));
    }

    #[test]
    fn los_eventos_de_otras_sesiones_se_ignoran() {
        let race = with_session(&make_race(), 0, "ses-1");
        assert_eq!(
            apply_race_event(
                &race,
                &event("session.idle", json!({ "sessionID": "otra" })),
                3000
            ),
            race
        );
        assert_eq!(
            apply_race_event(&race, &RaceEvent::new("session.idle"), 3000),
            race
        );
    }

    #[test]
    fn solo_gana_una_corrida_con_exito() {
        let mut race = with_session(&make_race(), 0, "ses-a");
        let second_id = race.runs[1].id.clone();
        race = start_run(&race, &second_id, "ses-b", 2000);
        let first_id = race.runs[0].id.clone();
        assert_eq!(choose_winner(&race, &first_id, 3000), race);
        race = finish_run(&race, &first_id, &FinishRunInput::default(), 3000);
        let chosen = choose_winner(&race, &first_id, 4000);
        assert_eq!(chosen.winner_run_id.as_deref(), Some(first_id.as_str()));
        assert_eq!(chosen.runs[0].status, RaceRunStatus::Winner);
        assert_eq!(chosen.runs[1].status, RaceRunStatus::Running);
        assert_eq!(race_status(&chosen), RaceStatus::Settled);
    }

    #[test]
    fn la_limpieza_cubre_perdedoras_con_sesion_o_worktree_nunca_la_ganadora() {
        let race = finished_race();
        let chosen = choose_winner(&race, &race.runs[0].id, 4000);
        assert_eq!(
            runs_needing_cleanup(&chosen)
                .iter()
                .map(|run| run.id.clone())
                .collect::<Vec<_>>(),
            vec![race.runs[1].id.clone()]
        );
        let cleaned = mark_cleaned(&chosen, &race.runs[1].id, None, 5000);
        assert!(runs_needing_cleanup(&cleaned).is_empty());
        assert_eq!(cleaned.runs[1].cleaned_at, Some(5000));
    }

    #[test]
    fn solo_la_ganadora_con_worktree_y_sin_fusion_previa_se_puede_fusionar() {
        let finished = finished_race();
        assert_eq!(mergeable_winner(&finished), None);
        let chosen = choose_winner(&finished, &finished.runs[0].id, 4000);
        assert_eq!(
            mergeable_winner(&chosen).map(|run| run.id.as_str()),
            Some(finished.runs[0].id.as_str())
        );

        let merged = record_merge(
            &chosen,
            RaceMergeOutcome {
                status: RaceMergeStatus::Merged,
                files: 2,
                additions: 3,
                deletions: 1,
                conflicts: Vec::new(),
                message: None,
            },
            5000,
        );
        let merge = merged.merge.as_ref().unwrap();
        assert_eq!(merge.run_id, finished.runs[0].id);
        assert_eq!(merge.status, RaceMergeStatus::Merged);
        assert_eq!(merge.files, 2);
        assert_eq!(merge.additions, 3);
        assert_eq!(merge.deletions, 1);
        assert_eq!(mergeable_winner(&merged), None);
        assert_eq!(
            record_merge(
                &merged,
                RaceMergeOutcome {
                    status: RaceMergeStatus::Conflict,
                    files: merge.files,
                    additions: merge.additions,
                    deletions: merge.deletions,
                    conflicts: merge.conflicts.clone(),
                    message: merge.message.clone(),
                },
                6000
            ),
            merged
        );
    }

    #[test]
    fn un_fallo_de_fusion_se_guarda_y_permite_reintentar() {
        let race = choose_winner(&finished_race(), "race-1-run-2", 4000);
        let failed = record_merge(
            &race,
            RaceMergeOutcome {
                status: RaceMergeStatus::Failed,
                files: 0,
                additions: 0,
                deletions: 0,
                conflicts: Vec::new(),
                message: Some("roto".into()),
            },
            5000,
        );
        assert_eq!(
            failed.merge.as_ref().map(|merge| merge.status),
            Some(RaceMergeStatus::Failed)
        );
        assert_eq!(
            failed.merge.as_ref().and_then(|merge| merge.message.as_deref()),
            Some("roto")
        );
        assert_eq!(
            mergeable_winner(&failed).map(|run| run.id.as_str()),
            Some("race-1-run-2")
        );
        let retried = record_merge(
            &failed,
            RaceMergeOutcome {
                status: RaceMergeStatus::Conflict,
                files: 1,
                additions: 0,
                deletions: 0,
                conflicts: vec!["a.ts".into()],
                message: None,
            },
            6000,
        );
        let merge = retried.merge.unwrap();
        assert_eq!(merge.status, RaceMergeStatus::Conflict);
        assert_eq!(merge.conflicts, vec!["a.ts".to_string()]);
    }

    #[test]
    fn una_ganadora_sin_worktree_no_se_fusiona() {
        let race = choose_winner(&finished_race(), "race-1-run-2", 4000);
        let mut shared = race;
        for run in &mut shared.runs {
            run.worktree = None;
        }
        assert_eq!(mergeable_winner(&shared), None);
    }

    #[test]
    fn descartar_no_permite_quitar_la_ganadora() {
        let race = choose_winner(&finished_race(), "race-1-run-1", 4000);
        assert_eq!(discard_run(&race, "race-1-run-1", 5000), race);
        let discarded = discard_run(&race, "race-1-run-2", 5000);
        assert_eq!(discarded.runs[1].status, RaceRunStatus::Discarded);
        assert_eq!(discarded.runs[1].ended_at, Some(3000));
    }

    #[test]
    fn una_corrida_descartada_no_revive_con_eventos_tardios() {
        let mut race = with_session(&make_race(), 0, "ses-1");
        let run_id = race.runs[0].id.clone();
        race = discard_run(&race, &run_id, 3000);
        race = fail_run(&race, &run_id, "tarde", 4000);
        race = wait_run(&race, &run_id, RaceRunWaiting::Permission);
        race = start_run(&race, &run_id, "ses-1", 5000);
        assert_eq!(race.runs[0].status, RaceRunStatus::Discarded);
        assert_eq!(race.runs[0].error, None);
    }

    #[test]
    fn totales_de_la_carrera() {
        let race = finished_race();
        assert_eq!(
            race_totals(&race),
            RaceTotals {
                cost: 3.0,
                tokens: RaceRunTokens::default(),
                files: 0,
                additions: 0,
                deletions: 0,
                finished: 2,
                total: 2,
            }
        );
    }

    #[test]
    fn resuelve_el_proyecto_por_ruta_canonica_o_por_prefijo() {
        let projects = vec![
            ProjectRef {
                id: "p1".into(),
                canonical: "/repo".into(),
            },
            ProjectRef {
                id: "p2".into(),
                canonical: "/otro".into(),
            },
        ];
        let find = |project_path: &str, repo_path: Option<&str>| {
            project_id_for(
                &projects,
                &ProjectIdInput {
                    project_path: project_path.into(),
                    repo_path: repo_path.map(str::to_string),
                },
            )
        };
        assert_eq!(find("/repo", None).as_deref(), Some("p1"));
        assert_eq!(find("/repo/wt/a", Some("/repo")).as_deref(), Some("p1"));
        assert_eq!(find("/desconocido", None), None);
        let solo = vec![ProjectRef {
            id: "solo".into(),
            canonical: "/x".into(),
        }];
        assert_eq!(
            project_id_for(
                &solo,
                &ProjectIdInput {
                    project_path: "/y".into(),
                    repo_path: None,
                }
            )
            .as_deref(),
            Some("solo")
        );
    }

    #[test]
    fn resume_el_primer_mensaje_del_asistente_y_recorta() {
        let message = |value: Value| -> RawSessionMessage {
            serde_json::from_value(value).unwrap()
        };
        let messages = vec![
            message(json!({ "type": "user", "id": "u1", "text": "hola" })),
            message(json!({
                "type": "assistant",
                "id": "a1",
                "content": [
                    { "type": "reasoning", "text": "pensando" },
                    { "type": "text", "text": "  hecho  " }
                ]
            })),
        ];
        assert_eq!(
            run_summary_from_messages(&messages, DEFAULT_SUMMARY_MAX_LENGTH).as_deref(),
            Some("hecho")
        );
        assert_eq!(
            run_summary_from_messages(
                &[message(json!({
                    "type": "assistant",
                    "id": "a2",
                    "content": [{ "type": "text", "text": "x".repeat(20) }]
                }))],
                10
            )
            .as_deref(),
            Some("xxxxxxxxx…")
        );
        assert_eq!(
            run_summary_from_messages(
                &[message(json!({ "type": "user", "id": "u", "text": "solo" }))],
                DEFAULT_SUMMARY_MAX_LENGTH
            ),
            None
        );
    }

    #[test]
    fn una_corrida_en_espera_no_cuenta_como_viva_tras_cambiar_a_ganadora() {
        let mut race = with_session(&make_race(), 0, "ses-1");
        let run_id = race.runs[0].id.clone();
        race = wait_run(&race, &run_id, RaceRunWaiting::Form);
        assert_eq!(race.runs[0].status, RaceRunStatus::Waiting);
        assert!(race_is_live(&race));
    }

    #[test]
    fn fallback_del_mensaje_de_error_y_eventos_desconocidos() {
        let mut race = with_session(&make_race(), 0, "ses-1");
        race = apply_race_event(
            &race,
            &event(
                "session.execution.failed",
                json!({ "sessionID": "ses-1", "error": { "name": "Timeout" } }),
            ),
            3000,
        );
        assert_eq!(race.runs[0].error.as_deref(), Some("Timeout"));

        let mut race = with_session(&make_race(), 0, "ses-1");
        race = apply_race_event(
            &race,
            &event("session.execution.failed", json!({ "sessionID": "ses-1" })),
            3000,
        );
        assert_eq!(race.runs[0].error.as_deref(), Some("La ejecución falló"));

        let race = with_session(&make_race(), 0, "ses-1");
        assert_eq!(
            apply_race_event(
                &race,
                &event("evento.desconocido", json!({ "sessionID": "ses-1" })),
                3000
            ),
            race
        );
    }
}
