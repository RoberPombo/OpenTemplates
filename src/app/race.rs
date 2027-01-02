//! Carreras multi-run desde la UI: formulario, persistencia y controles.
//!
//! La máquina de estados, serialización, recuperación, estimación y etiquetas
//! salen de `core::domain::race`; aquí se guardan una carrera por fichero, se
//! mapean estados a las filas de Slint y se validan las acciones de usuario.

use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::core::domain::race::{
    CreateRaceInput, RACE_OUTPUT_TOKEN_ESTIMATE, Race, RaceMergeOutcome, RaceModelRef, RaceRun,
    RaceRunStatus, RaceRunWaiting, can_choose_winner, choose_winner, create_race,
    discard_confirm_text, discard_run, estimate_race_cost, merge_status_label, parse_race,
    race_status, race_status_label, race_totals, recover_race, record_merge, run_duration,
    run_status_label, serialize_race, winner_confirm_text, winner_run,
};
use crate::core::model::{ModelDetail, Workspace};
use crate::core::state::AppState;
use crate::{RaceItem, RaceRunItem};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RaceForm {
    pub prompt: String,
    pub models: String,
    pub agent: String,
    pub use_worktrees: bool,
}

#[derive(Debug, Clone)]
pub struct RaceSnapshot {
    pub boot_id: String,
    pub races: Vec<Race>,
}

#[derive(Debug, Clone)]
pub struct RaceSaved {
    pub snapshot: RaceSnapshot,
    pub race: Race,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct RaceConfirm {
    pub race_id: String,
    pub run_id: String,
    pub action: String,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct RaceActionResult {
    pub snapshot: RaceSnapshot,
    pub message: String,
}

/// Identificador de este arranque de la app para recuperar carreras vivas que
/// quedaron huérfanas de una sesión anterior.
pub fn boot_id() -> &'static str {
    static BOOT_ID: OnceLock<String> = OnceLock::new();
    BOOT_ID.get_or_init(|| format!("boot-{}", uuid::Uuid::new_v4().simple()))
}

fn races_dir(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("races")
}

fn race_path(data_dir: &std::path::Path, race_id: &str) -> PathBuf {
    races_dir(data_dir).join(format!("{race_id}.json"))
}

fn save_race(state: &AppState, race: &Race) -> Result<(), String> {
    let dir = races_dir(&state.data_dir);
    fs::create_dir_all(&dir)
        .map_err(|error| format!("No se pudo crear {}: {error}", dir.display()))?;
    let path = race_path(&state.data_dir, &race.id);
    let tmp = path.with_extension("json.tmp");
    let raw = serialize_race(race);
    fs::write(&tmp, raw)
        .map_err(|error| format!("No se pudo escribir {}: {error}", tmp.display()))?;
    fs::rename(&tmp, &path)
        .map_err(|error| format!("No se pudo guardar {}: {error}", path.display()))
}

fn load_race(state: &AppState, race_id: &str) -> Result<Race, String> {
    let id = race_id.trim();
    if id.is_empty() {
        return Err("Selecciona una carrera.".into());
    }
    let path = race_path(&state.data_dir, id);
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer la carrera '{id}': {error}"))?;
    parse_race(Some(&raw)).ok_or_else(|| format!("La carrera '{id}' no es válida."))
}

/// Lista las carreras persistidas, recuperando las corridas vivas de otro
/// arranque como fallidas. Ignora ficheros corruptos.
pub fn refresh(state: &AppState, boot_id: &str, now: i64) -> Result<RaceSnapshot, String> {
    let dir = races_dir(&state.data_dir);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(RaceSnapshot {
                boot_id: boot_id.to_string(),
                races: Vec::new(),
            });
        }
        Err(error) => {
            return Err(format!("No se pudieron leer las carreras: {error}"));
        }
    };
    let mut races = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(race) = parse_race(Some(&raw)) else {
            continue;
        };
        let recovered = recover_race(&race, boot_id, now);
        if recovered != race {
            save_race(state, &recovered)?;
        }
        races.push(recovered);
    }
    races.sort_by(|left, right| {
        right
            .created_at
            .cmp(&left.created_at)
            .then_with(|| right.id.cmp(&left.id))
    });
    Ok(RaceSnapshot {
        boot_id: boot_id.to_string(),
        races,
    })
}

/// Trocea el texto de modelos (`provider/modelo` o `provider/modelo|Nombre`),
/// una entrada por línea.
pub fn parse_models_text(text: &str) -> Result<Vec<RaceModelRef>, String> {
    let mut models = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let (reference, name) = match line.split_once('|') {
            Some((reference, name)) => (reference.trim(), Some(name.trim())),
            None => (line, None),
        };
        let Some((provider_id, model_id)) = reference.split_once('/') else {
            return Err(format!(
                "Línea {} de modelos no válida: usa «provider/modelo» o «provider/modelo | Nombre».",
                index + 1
            ));
        };
        let provider_id = provider_id.trim();
        let model_id = model_id.trim();
        if provider_id.is_empty() || model_id.is_empty() {
            return Err(format!(
                "La línea {} de modelos necesita proveedor y modelo.",
                index + 1
            ));
        }
        let name = name
            .filter(|name| !name.is_empty())
            .unwrap_or(model_id)
            .to_string();
        models.push(RaceModelRef {
            key: format!("{provider_id}/{model_id}"),
            provider_id: provider_id.to_string(),
            id: model_id.to_string(),
            name,
        });
    }
    Ok(models)
}

fn selected_workspace(state: &AppState, workspace_id: &str) -> Result<Workspace, String> {
    let id = workspace_id.trim();
    if id.is_empty() {
        return Err("Selecciona un workspace.".into());
    }
    state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .iter()
        .find(|workspace| workspace.id == id)
        .cloned()
        .ok_or_else(|| format!("El workspace '{id}' no existe."))
}

/// Crea y persiste una carrera validada por el dominio para el workspace.
pub fn create(
    state: &AppState,
    workspace_id: &str,
    form: &RaceForm,
    boot_id: &str,
    now: i64,
) -> Result<RaceSaved, String> {
    let workspace = selected_workspace(state, workspace_id)?;
    if workspace.project_path.trim().is_empty() {
        return Err(format!(
            "El workspace '{}' no tiene carpeta base para la carrera.",
            workspace.id
        ));
    }
    let models = parse_models_text(&form.models)?;
    let agent = (!form.agent.trim().is_empty()).then(|| form.agent.trim().to_string());
    let race = create_race(CreateRaceInput {
        id: format!("race-{}", uuid::Uuid::new_v4().simple()),
        workspace_id: workspace.id.clone(),
        prompt: form.prompt.clone(),
        agent,
        use_worktrees: form.use_worktrees,
        boot_id: Some(boot_id.to_string()),
        models,
        base_directory: workspace.project_path.clone(),
        base_branch: workspace.branch.clone(),
        now: Some(now),
    })?;
    save_race(state, &race)?;
    let snapshot = refresh(state, boot_id, now)?;
    Ok(RaceSaved {
        snapshot,
        summary: format!("Carrera creada con {} corrida(s).", race.runs.len()),
        race,
    })
}

/// Prepara el texto de confirmación de una acción (elegir ganadora o descartar).
pub fn preview_action(
    state: &AppState,
    race_id: &str,
    run_id: &str,
    action: &str,
) -> Result<RaceConfirm, String> {
    let race = load_race(state, race_id)?;
    let run = race
        .runs
        .iter()
        .find(|run| run.id == run_id)
        .ok_or_else(|| format!("La corrida '{run_id}' no existe."))?;
    match action.trim() {
        "winner" => {
            if race.winner_run_id.is_some() {
                return Err("La carrera ya tiene ganadora.".into());
            }
            if !can_choose_winner(run) {
                return Err("Solo una corrida con éxito puede ser ganadora.".into());
            }
            Ok(RaceConfirm {
                race_id: race.id.clone(),
                run_id: run.id.clone(),
                action: "winner".into(),
                title: "Elegir ganadora".into(),
                text: winner_confirm_text(&race, run),
            })
        }
        "discard" => {
            if race.winner_run_id.as_deref() == Some(run_id) {
                return Err("No se puede descartar la corrida ganadora.".into());
            }
            if run.status == RaceRunStatus::Discarded {
                return Err("La corrida ya está descartada.".into());
            }
            Ok(RaceConfirm {
                race_id: race.id.clone(),
                run_id: run.id.clone(),
                action: "discard".into(),
                title: "Descartar corrida".into(),
                text: discard_confirm_text(run),
            })
        }
        other => Err(format!("Acción de carrera no válida: '{other}'.")),
    }
}

/// Aplica una acción confirmada y persiste la carrera.
pub fn apply_action(
    state: &AppState,
    race_id: &str,
    run_id: &str,
    action: &str,
    boot_id: &str,
    now: i64,
) -> Result<RaceActionResult, String> {
    let race = load_race(state, race_id)?;
    let run = race
        .runs
        .iter()
        .find(|run| run.id == run_id)
        .ok_or_else(|| format!("La corrida '{run_id}' no existe."))?;
    let message = match action.trim() {
        "winner" => {
            if race.winner_run_id.is_some() {
                return Err("La carrera ya tiene ganadora.".into());
            }
            if !can_choose_winner(run) {
                return Err("Solo una corrida con éxito puede ser ganadora.".into());
            }
            let model = run.model.name.clone();
            let updated = choose_winner(&race, run_id, now);
            if updated.winner_run_id.as_deref() != Some(run_id) {
                return Err("No se pudo marcar la ganadora.".into());
            }
            save_race(state, &updated)?;
            format!("Ganadora elegida: {model}.")
        }
        "discard" => {
            if race.winner_run_id.as_deref() == Some(run_id) {
                return Err("No se puede descartar la corrida ganadora.".into());
            }
            if run.status == RaceRunStatus::Discarded {
                return Err("La corrida ya está descartada.".into());
            }
            let model = run.model.name.clone();
            let updated = discard_run(&race, run_id, now);
            if updated == race {
                return Err("No se pudo descartar la corrida.".into());
            }
            save_race(state, &updated)?;
            format!("Corrida descartada: {model}.")
        }
        other => return Err(format!("Acción de carrera no válida: '{other}'.")),
    };
    let snapshot = refresh(state, boot_id, now)?;
    Ok(RaceActionResult { snapshot, message })
}

pub struct WinnerMergeInput<'a> {
    pub race_id: &'a str,
    pub status: &'a str,
    pub files: i64,
    pub additions: i64,
    pub deletions: i64,
    pub message: Option<String>,
}

/// Registra el resultado de fusionar la ganadora (lo usa la UI si el usuario
/// confirma que ya aplicó los cambios en el workspace).
pub fn record_winner_merge(
    state: &AppState,
    input: WinnerMergeInput<'_>,
    now: i64,
) -> Result<Race, String> {
    let WinnerMergeInput {
        race_id,
        status,
        files,
        additions,
        deletions,
        message,
    } = input;
    let race = load_race(state, race_id)?;
    let status = match status.trim() {
        "merged" => crate::core::domain::race::RaceMergeStatus::Merged,
        "empty" => crate::core::domain::race::RaceMergeStatus::Empty,
        "conflict" => crate::core::domain::race::RaceMergeStatus::Conflict,
        "failed" => crate::core::domain::race::RaceMergeStatus::Failed,
        other => return Err(format!("Estado de fusión no válido: '{other}'.")),
    };
    if crate::core::domain::race::mergeable_winner(&race).is_none() {
        return Err("No hay una ganadora fusionable (con worktree y sin fusión previa).".into());
    }
    let updated = record_merge(
        &race,
        RaceMergeOutcome {
            status,
            files,
            additions,
            deletions,
            conflicts: Vec::new(),
            message,
        },
        now,
    );
    save_race(state, &updated)?;
    Ok(updated)
}

/// Estima tokens y coste de las corridas del formulario con el catálogo dado.
pub fn estimate_form(
    prompt: &str,
    models_text: &str,
    details: &[ModelDetail],
) -> Result<String, String> {
    let models = parse_models_text(models_text)?;
    if models.is_empty() {
        return Ok("Añade al menos 2 modelos para estimar.".into());
    }
    let selected: Vec<Option<&ModelDetail>> = models
        .iter()
        .map(|model| {
            details.iter().find(|detail| {
                detail.key == model.key
                    || (detail.provider_id == model.provider_id && detail.id == model.id)
            })
        })
        .collect();
    let estimate = estimate_race_cost(&selected, prompt, RACE_OUTPUT_TOKEN_ESTIMATE);
    let mut lines = Vec::new();
    for (model, cost) in models.iter().zip(estimate.per_run.iter()) {
        lines.push(format!(
            "{}: {}",
            model.name,
            cost.map(|value| format!("{value:.4} USD"))
                .unwrap_or_else(|| "sin precios".into())
        ));
    }
    lines.push(match estimate.total {
        Some(total) => format!("Total estimado: {:.4} USD.", total),
        None => "Total no disponible: faltan precios de algún modelo.".into(),
    });
    Ok(lines.join("\n"))
}

fn truncate(text: &str, limit: usize) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= limit {
        return normalized;
    }
    let mut clipped: String = normalized.chars().take(limit.saturating_sub(1)).collect();
    clipped.push('…');
    clipped
}

pub fn race_item(race: &Race) -> RaceItem {
    let totals = race_totals(race);
    let mut detail = format!(
        "{} corrida(s) · {}/{} terminadas · {:.3} USD",
        race.runs.len(),
        totals.finished,
        totals.total,
        totals.cost
    );
    if let Some(merge) = &race.merge {
        detail.push_str(&format!(" · {}", merge_status_label(merge)));
    }
    RaceItem {
        id: race.id.as_str().into(),
        title: truncate(&race.prompt, 64).into(),
        status: race_status_label(race_status(race)).into(),
        detail: detail.into(),
    }
}

pub fn race_items(races: &[Race]) -> Vec<RaceItem> {
    races.iter().map(race_item).collect()
}

fn waiting_label(waiting: &Option<RaceRunWaiting>) -> Option<&'static str> {
    match waiting {
        Some(RaceRunWaiting::Permission) => Some("permiso"),
        Some(RaceRunWaiting::Form) => Some("formulario"),
        None => None,
    }
}

pub fn run_item(race: &Race, run: &RaceRun) -> RaceRunItem {
    let mut detail = vec![format!("coste {:.3} USD", run.cost)];
    if run.tokens.input != 0 || run.tokens.output != 0 {
        detail.push(format!(
            "tokens {} in / {} out",
            run.tokens.input, run.tokens.output
        ));
    }
    if let Some(changes) = &run.changes {
        detail.push(format!(
            "{} fichero(s) +{} -{}",
            changes.files, changes.additions, changes.deletions
        ));
    }
    let duration = run_duration(run);
    if duration > 0 {
        detail.push(format!("{} s", duration / 1000));
    }
    if let Some(waiting) = waiting_label(&run.waiting_for) {
        detail.push(format!("espera {waiting}"));
    }
    if let Some(error) = run.error.as_deref().filter(|text| !text.is_empty()) {
        detail.push(format!("error: {error}"));
    }
    if let Some(error) = run.cleanup_error.as_deref().filter(|text| !text.is_empty()) {
        detail.push(format!("limpieza: {error}"));
    }
    if let Some(summary) = run.summary.as_deref().filter(|text| !text.is_empty()) {
        detail.push(format!("resumen: {}", truncate(summary, 80)));
    }
    RaceRunItem {
        id: run.id.as_str().into(),
        race_id: race.id.as_str().into(),
        model: run.model.name.as_str().into(),
        status: run_status_label(run).into(),
        detail: detail.join(" · ").into(),
        can_choose: can_choose_winner(run) && race.winner_run_id.is_none(),
        can_discard: race.winner_run_id.as_deref() != Some(run.id.as_str())
            && run.status != RaceRunStatus::Discarded,
        is_winner: winner_run(race).is_some_and(|winner| winner.id == run.id),
    }
}

pub fn run_items(races: &[Race], selected_race_id: Option<&str>) -> Vec<RaceRunItem> {
    let selected = selected_race_id
        .and_then(|id| races.iter().find(|race| race.id == id))
        .or_else(|| races.first());
    selected
        .map(|race| race.runs.iter().map(|run| run_item(race, run)).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::race::{
        FinishRunInput, RaceStatus, finish_run, start_run,
    };
    use crate::core::model::{ModelCost, WorkspaceMode};
    use std::path::Path;

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-race-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn state_with_workspace(label: &str) -> (PathBuf, AppState) {
        let root = temp_root(label);
        let state = AppState::load(root.join("data"));
        state.workspaces.lock().unwrap().push(Workspace {
            id: "w1".into(),
            name: "Demo".into(),
            mode: WorkspaceMode::Adhoc,
            project_path: "/repo".into(),
            branch: Some("main".into()),
            ..Workspace::default()
        });
        (root, state)
    }

    fn form() -> RaceForm {
        RaceForm {
            prompt: "Añade validación y tests".into(),
            models: "anthropic/claude|Claude\nopenai/gpt|GPT".into(),
            agent: "build".into(),
            use_worktrees: true,
        }
    }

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
    fn crea_carrera_persiste_y_mapea_estado_y_corridas() {
        let (root, state) = state_with_workspace("crear");
        let saved = create(&state, "w1", &form(), "boot-a", 1000).unwrap();
        assert_eq!(saved.race.workspace_id, "w1");
        assert_eq!(saved.race.prompt, "Añade validación y tests");
        assert_eq!(saved.race.agent.as_deref(), Some("build"));
        assert!(saved.race.use_worktrees);
        assert_eq!(saved.race.runs.len(), 2);
        assert_eq!(saved.race.runs[0].model.name, "Claude");
        assert_eq!(saved.race.runs[1].model.key, "openai/gpt");
        assert_eq!(saved.race.runs[0].directory, "/repo");
        assert_eq!(saved.race.runs[0].branch.as_deref(), Some("main"));
        assert_eq!(saved.snapshot.races.len(), 1);
        assert_eq!(
            race_status(&saved.snapshot.races[0]),
            RaceStatus::Running
        );

        let item = race_item(&saved.race);
        assert_eq!(item.status.as_str(), "en curso");
        assert!(item.title.as_str().contains("Añade validación"));
        assert!(item.detail.as_str().contains("2 corrida(s)"));
        assert!(item.detail.as_str().contains("0/2 terminadas"));

        let runs = run_items(&saved.snapshot.races, Some(&saved.race.id));
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].model.as_str(), "Claude");
        assert_eq!(runs[0].status.as_str(), "preparando");
        assert!(!runs[0].can_choose);
        assert!(runs[0].can_discard);
        assert!(!runs[0].is_winner);

        let reloaded = refresh(&state, "boot-a", 2000).unwrap();
        assert_eq!(reloaded.races.len(), 1);
        assert_eq!(reloaded.races[0].id, saved.race.id);
        assert_eq!(reloaded.races[0].runs.len(), 2);

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn valida_formulario_y_errores_de_workspace() {
        let (root, state) = state_with_workspace("validar");
        let invalid = [
            (
                RaceForm {
                    prompt: "  ".into(),
                    ..form()
                },
                "El encargo no puede estar vacío.",
            ),
            (
                RaceForm {
                    models: "anthropic/claude|Claude".into(),
                    ..form()
                },
                "Elige al menos 2 modelos.",
            ),
            (
                RaceForm {
                    models: "anthropic/claude\nanthropic/claude".into(),
                    ..form()
                },
                "Hay modelos repetidos",
            ),
            (
                RaceForm {
                    models: "sin-slash\nopenai/gpt".into(),
                    ..form()
                },
                "Línea 1 de modelos no válida",
            ),
        ];
        for (candidate, expected) in invalid {
            let error = create(&state, "w1", &candidate, "boot-a", 10).unwrap_err();
            assert!(error.contains(expected), "{error} -> {expected}");
        }
        let missing = create(&state, "no-existe", &form(), "boot-a", 10).unwrap_err();
        assert!(missing.contains("no existe"));

        state.workspaces.lock().unwrap().push(Workspace {
            id: "vacio".into(),
            name: "Vacío".into(),
            mode: WorkspaceMode::Adhoc,
            ..Workspace::default()
        });
        let error = create(&state, "vacio", &form(), "boot-a", 10).unwrap_err();
        assert!(error.contains("no tiene carpeta"));
        assert!(refresh(&state, "boot-a", 10).unwrap().races.is_empty());

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn confirma_y_aplica_ganadora_y_descartes() {
        let (root, state) = state_with_workspace("acciones");
        let saved = create(&state, "w1", &form(), "boot-a", 1000).unwrap();
        let race_id = saved.race.id.clone();
        let first = saved.race.runs[0].id.clone();
        let second = saved.race.runs[1].id.clone();

        // Aún preparada: no se puede elegir ganadora.
        let error = preview_action(&state, &race_id, &first, "winner").unwrap_err();
        assert!(error.contains("con éxito"), "{error}");

        // Simula el fin de la primera corrida y persiste.
        let mut race = load_race(&state, &race_id).unwrap();
        race = start_run(&race, &first, "ses-a", 2000);
        race = finish_run(
            &race,
            &first,
            &FinishRunInput {
                cost: Some(0.42),
                summary: Some(Some("Listo".into())),
                ..Default::default()
            },
            3000,
        );
        save_race(&state, &race).unwrap();

        let confirm = preview_action(&state, &race_id, &first, "winner").unwrap();
        assert_eq!(confirm.action, "winner");
        assert!(confirm.text.contains("Claude"));
        assert!(confirm.text.contains("worktree"));
        let applied = apply_action(&state, &race_id, &first, "winner", "boot-a", 4000).unwrap();
        assert!(applied.message.contains("Claude"));
        let race = load_race(&state, &race_id).unwrap();
        assert_eq!(race.winner_run_id.as_deref(), Some(first.as_str()));
        assert_eq!(race.runs[0].status, RaceRunStatus::Winner);
        assert_eq!(race_status(&race), RaceStatus::Settled);
        let races = refresh(&state, "boot-a", 4000).unwrap().races;
        let runs = run_items(&races, Some(&race_id));
        assert!(runs[0].is_winner);
        assert!(!runs[0].can_choose);
        assert!(!runs[0].can_discard);
        assert!(runs[1].can_discard);

        // La ganadora no se puede descartar ni volver a elegir otra.
        let error = preview_action(&state, &race_id, &first, "discard").unwrap_err();
        assert!(error.contains("ganadora"));
        let error = preview_action(&state, &race_id, &second, "winner").unwrap_err();
        assert!(error.contains("ya tiene ganadora"));

        let confirm = preview_action(&state, &race_id, &second, "discard").unwrap();
        assert!(confirm.text.contains("GPT"));
        let applied =
            apply_action(&state, &race_id, &second, "discard", "boot-a", 5000).unwrap();
        assert!(applied.message.contains("GPT"));
        let race = load_race(&state, &race_id).unwrap();
        assert_eq!(race.runs[1].status, RaceRunStatus::Discarded);

        let error = preview_action(&state, &race_id, &second, "discard").unwrap_err();
        assert!(error.contains("ya está descartada"));
        let error = preview_action(&state, &race_id, &first, "otra").unwrap_err();
        assert!(error.contains("no válida"));

        // Fusión de la ganadora con worktree.
        let race = load_race(&state, &race_id).unwrap();
        let mut with_worktree = race.clone();
        with_worktree.runs[0].worktree = Some("/wt/run-1".into());
        save_race(&state, &with_worktree).unwrap();
        let merged = record_winner_merge(
            &state,
            WinnerMergeInput {
                race_id: &race_id,
                status: "merged",
                files: 2,
                additions: 5,
                deletions: 1,
                message: Some("ok".into()),
            },
            6000,
        )
        .unwrap();
        assert!(merged.merge.is_some());
        assert!(race_item(&merged).detail.as_str().contains("fusionada"));
        let error = record_winner_merge(
            &state,
            WinnerMergeInput {
                race_id: &race_id,
                status: "raro",
                files: 0,
                additions: 0,
                deletions: 0,
                message: None,
            },
            7000,
        )
        .unwrap_err();
        assert!(error.contains("Estado de fusión no válido"), "{error}");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recupera_corridas_vivas_de_otro_arranque_e_ignora_corruptas() {
        let (root, state) = state_with_workspace("recuperar");
        let saved = create(&state, "w1", &form(), "boot-viejo", 1000).unwrap();
        let race_id = saved.race.id.clone();
        let path = race_path(&state.data_dir, &race_id);
        assert!(Path::new(&path).is_file());
        // Fichero corrupto que debe ignorarse.
        fs::write(races_dir(&state.data_dir).join("roto.json"), "{nope").unwrap();

        let snapshot = refresh(&state, "boot-nuevo", 9000).unwrap();
        assert_eq!(snapshot.races.len(), 1);
        let race = &snapshot.races[0];
        assert_eq!(race.status, RaceStatus::Finished);
        assert!(race.runs.iter().all(|run| {
            run.status == RaceRunStatus::Failed
                && run.error.as_deref() == Some("La app se cerró durante la arena.")
                && run.ended_at == Some(9000)
        }));
        // El estado recuperado quedó persistido.
        let reloaded = parse_race(Some(&fs::read_to_string(&path).unwrap())).unwrap();
        assert_eq!(reloaded.status, RaceStatus::Finished);
        let runs = run_items(&snapshot.races, None);
        assert_eq!(runs[0].status.as_str(), "fallida");
        assert!(!runs[0].detail.as_str().contains("limpieza"));
        assert!(runs[0].detail.as_str().contains("error: La app se cerró"));

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn estima_coste_con_catalogo_y_sin_precios() {
        let catalog = vec![details(3.0, 15.0)];
        let text = estimate_form(
            "hola",
            "anthropic/claude|Claude\nopenai/gpt|GPT",
            &catalog,
        )
        .unwrap();
        assert!(text.contains("Claude:"));
        assert!(text.contains("USD"));
        assert!(text.contains("GPT: sin precios"));
        assert!(text.contains("Total no disponible"));

        let catalog = vec![details(3.0, 15.0)];
        let text = estimate_form("hola", "anthropic/claude", &catalog).unwrap();
        assert!(text.contains("Total estimado:"));
        assert!(estimate_form("hola", "", &catalog)
            .unwrap()
            .contains("al menos 2 modelos"));
        assert!(estimate_form("hola", "malo", &catalog).is_err());
    }
}
