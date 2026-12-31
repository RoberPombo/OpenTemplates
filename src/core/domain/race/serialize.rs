//! Persistencia de la carrera, portada de `OpenConfApp/src/domain/race/serialize.ts`:
//! serializar, parsear, normalizar datos antiguos y recuperar corridas vivas
//! tras reabrir la app. El formato y su tolerancia no dependen de la UI.

use serde::Serialize;
use serde_json::{Map, Value};

use super::state::{
    Race, RaceMerge, RaceMergeStatus, RaceRun, RaceRunChanges, RaceRunStatus, RaceRunTokens,
    RaceRunWaiting, RaceStatus, is_active_run, race_status,
};

const SERIAL_VERSION: u32 = 1;

#[derive(Serialize)]
struct RaceEnvelope<'a> {
    version: u32,
    race: &'a Race,
}

pub fn serialize_race(race: &Race) -> String {
    serde_json::to_string(&RaceEnvelope {
        version: SERIAL_VERSION,
        race,
    })
    .unwrap_or_default()
}

fn string_or_null(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_string)
}

fn number_or(value: Option<&Value>, fallback: f64) -> f64 {
    value
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
        .unwrap_or(fallback)
}

fn integer_or(value: Option<&Value>, fallback: i64) -> i64 {
    value
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
        .map(|number| number as i64)
        .unwrap_or(fallback)
}

fn timestamp_or(value: Option<&Value>) -> Option<i64> {
    let value = value?;
    if !value.is_number() {
        return None;
    }
    value.as_f64().map(|number| number as i64)
}

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn normalize_run(value: &Value) -> Option<RaceRun> {
    let run = value.as_object()?;
    let id = run.get("id")?.as_str()?;
    let status = RaceRunStatus::parse(run.get("status")?.as_str()?)?;
    let model = run.get("model")?.as_object()?;
    let key = model.get("key")?.as_str()?;
    let provider_id = model.get("providerID")?.as_str()?;
    let model_id = model.get("id")?.as_str()?;
    let name = model
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(model_id);

    let empty = Map::new();
    let tokens = run
        .get("tokens")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let changes = match run.get("changes") {
        None | Some(Value::Null) => None,
        Some(Value::Object(map)) => Some(RaceRunChanges {
            files: integer_or(map.get("files"), 0),
            additions: integer_or(map.get("additions"), 0),
            deletions: integer_or(map.get("deletions"), 0),
        }),
        Some(value) if !is_truthy(value) => None,
        Some(_) => Some(RaceRunChanges::default()),
    };
    let waiting_for = match run.get("waitingFor").and_then(Value::as_str) {
        Some("permission") => Some(RaceRunWaiting::Permission),
        Some("form") => Some(RaceRunWaiting::Form),
        _ => None,
    };

    Some(RaceRun {
        id: id.to_string(),
        model: super::state::RaceModelRef {
            key: key.to_string(),
            provider_id: provider_id.to_string(),
            id: model_id.to_string(),
            name: name.to_string(),
        },
        status,
        directory: string_or_null(run.get("directory")).unwrap_or_default(),
        worktree: string_or_null(run.get("worktree")),
        branch: string_or_null(run.get("branch")),
        session_id: string_or_null(run.get("sessionId")),
        error: string_or_null(run.get("error")),
        cleanup_error: string_or_null(run.get("cleanupError")),
        cost: number_or(run.get("cost"), 0.0),
        tokens: RaceRunTokens {
            input: integer_or(tokens.get("input"), 0),
            output: integer_or(tokens.get("output"), 0),
        },
        changes,
        summary: string_or_null(run.get("summary")),
        waiting_for,
        started_at: timestamp_or(run.get("startedAt")),
        ended_at: timestamp_or(run.get("endedAt")),
        cleaned_at: timestamp_or(run.get("cleanedAt")),
    })
}

fn normalize_merge(value: &Value) -> Option<RaceMerge> {
    let merge = value.as_object()?;
    let run_id = merge.get("runId")?.as_str()?;
    let status = RaceMergeStatus::parse(merge.get("status")?.as_str()?)?;
    let conflicts = merge
        .get("conflicts")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Some(RaceMerge {
        run_id: run_id.to_string(),
        status,
        files: integer_or(merge.get("files"), 0),
        additions: integer_or(merge.get("additions"), 0),
        deletions: integer_or(merge.get("deletions"), 0),
        conflicts,
        message: string_or_null(merge.get("message")),
        at: integer_or(merge.get("at"), 0),
    })
}

/// Lee una carrera persistida; `None` si el JSON no tiene la forma esperada.
pub fn parse_race(raw: Option<&str>) -> Option<Race> {
    let raw = raw?;
    if raw.is_empty() {
        return None;
    }
    let payload: Value = serde_json::from_str(raw).ok()?;
    let wrapper = payload.as_object()?;
    if wrapper.get("version").and_then(Value::as_f64) != Some(SERIAL_VERSION as f64) {
        return None;
    }
    let race = wrapper.get("race")?.as_object()?;
    let id = race.get("id")?.as_str()?;
    let workspace_id = race.get("workspaceId")?.as_str()?;
    let prompt = race.get("prompt")?.as_str()?;
    let runs_values = race.get("runs")?.as_array()?;
    let runs: Vec<RaceRun> = runs_values
        .iter()
        .map(normalize_run)
        .collect::<Option<Vec<_>>>()?;
    let winner_run_id = string_or_null(race.get("winnerRunId")).filter(|winner| {
        !winner.is_empty() && runs.iter().any(|run| &run.id == winner)
    });
    let normalized = Race {
        id: id.to_string(),
        workspace_id: workspace_id.to_string(),
        prompt: prompt.to_string(),
        agent: string_or_null(race.get("agent")),
        use_worktrees: race.get("useWorktrees") == Some(&Value::Bool(true)),
        status: RaceStatus::Finished,
        runs,
        winner_run_id,
        created_at: integer_or(race.get("createdAt"), 0),
        updated_at: integer_or(race.get("updatedAt"), 0),
        boot_id: string_or_null(race.get("bootId")),
        merge: race.get("merge").and_then(normalize_merge),
    };
    let status = race_status(&normalized);
    Some(Race {
        status,
        ..normalized
    })
}

/// Tras reabrir la app las corridas activas ya no tienen quien las escuche.
/// Se marcan como fallidas para no fingir que siguen vivas.
pub fn recover_race(race: &Race, boot_id: &str, at: i64) -> Race {
    if race.boot_id.as_deref() == Some(boot_id) {
        return race.clone();
    }
    let runs: Vec<RaceRun> = race
        .runs
        .iter()
        .map(|run| {
            if !is_active_run(run) {
                return run.clone();
            }
            let mut next = run.clone();
            next.status = RaceRunStatus::Failed;
            next.error = Some("La app se cerró durante la arena.".to_string());
            next.waiting_for = None;
            next.ended_at = Some(run.ended_at.unwrap_or(at));
            next
        })
        .collect();
    let updated = Race {
        runs,
        ..race.clone()
    };
    let status = race_status(&updated);
    Race {
        runs: updated.runs,
        status,
        updated_at: at,
        ..updated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::race::state::{
        FinishRunInput, RaceMergeOutcome, choose_winner, create_race, finish_run, record_merge,
    };
    use crate::core::domain::race::test_support::{input, make_race, with_session};
    use serde_json::json;

    #[test]
    fn serializa_y_vuelve_a_leer_la_carrera() {
        let race = with_session(&make_race(), 0, "ses-1");
        let finished = finish_run(
            &race,
            "race-1-run-1",
            &FinishRunInput {
                cost: Some(1.0),
                ..Default::default()
            },
            3000,
        );
        let race = choose_winner(&finished, "race-1-run-1", 4000);
        let parsed = parse_race(Some(&serialize_race(&race))).unwrap();
        assert_eq!(parsed.id, race.id);
        assert_eq!(parsed.prompt, race.prompt);
        assert_eq!(parsed.winner_run_id.as_deref(), Some("race-1-run-1"));
        assert_eq!(parsed.status, RaceStatus::Settled);
        assert_eq!(parsed.runs[0].status, RaceRunStatus::Winner);
        assert_eq!(parsed.runs[0].session_id.as_deref(), Some("ses-1"));
        assert_eq!(parsed, race);
    }

    #[test]
    fn persiste_el_resultado_de_la_fusion() {
        let finished = finish_run(
            &with_session(&make_race(), 0, "ses-1"),
            "race-1-run-1",
            &FinishRunInput::default(),
            3000,
        );
        let chosen = choose_winner(&finished, "race-1-run-1", 4000);
        let merged = record_merge(
            &chosen,
            RaceMergeOutcome {
                status: RaceMergeStatus::Conflict,
                files: 2,
                additions: 5,
                deletions: 1,
                conflicts: vec!["src/a.ts".into()],
                message: Some("no aplica".into()),
            },
            5000,
        );
        let parsed = parse_race(Some(&serialize_race(&merged))).unwrap();
        assert_eq!(
            parsed.merge,
            Some(RaceMerge {
                run_id: "race-1-run-1".into(),
                status: RaceMergeStatus::Conflict,
                files: 2,
                additions: 5,
                deletions: 1,
                conflicts: vec!["src/a.ts".into()],
                message: Some("no aplica".into()),
                at: 5000,
            })
        );
    }

    #[test]
    fn un_json_invalido_o_con_otra_version_se_descarta() {
        assert_eq!(parse_race(None), None);
        assert_eq!(parse_race(Some("")), None);
        assert_eq!(parse_race(Some("nope")), None);
        assert_eq!(
            parse_race(Some(&json!({ "version": 99, "race": {} }).to_string())),
            None
        );
        assert_eq!(
            parse_race(Some(&json!({ "version": 1, "race": { "id": "x" } }).to_string())),
            None
        );
    }

    #[test]
    fn normaliza_los_campos_que_faltan_en_datos_antiguos() {
        let raw = json!({
            "version": 1,
            "race": {
                "id": "vieja",
                "workspaceId": "w1",
                "prompt": "encargo",
                "useWorktrees": true,
                "winnerRunId": "vieja-run-1",
                "runs": [
                    {
                        "id": "vieja-run-1",
                        "status": "succeeded",
                        "model": { "key": "anthropic/claude", "providerID": "anthropic", "id": "claude" }
                    },
                    {
                        "id": "vieja-run-2",
                        "status": "failed",
                        "model": { "key": "openai/gpt", "providerID": "openai", "id": "gpt", "name": "GPT" }
                    }
                ]
            }
        })
        .to_string();
        let race = parse_race(Some(&raw)).unwrap();
        assert_eq!(race.status, RaceStatus::Settled);
        assert_eq!(race.created_at, 0);
        let first = &race.runs[0];
        assert_eq!(first.directory, "");
        assert_eq!(first.worktree, None);
        assert_eq!(first.session_id, None);
        assert_eq!(first.cost, 0.0);
        assert_eq!(first.tokens, RaceRunTokens::default());
        assert_eq!(first.changes, None);
        assert_eq!(first.summary, None);
        assert_eq!(first.waiting_for, None);
        assert_eq!(first.started_at, None);
        assert_eq!(first.ended_at, None);
        assert_eq!(first.cleaned_at, None);
        assert_eq!(first.model.key, "anthropic/claude");
        assert_eq!(first.model.provider_id, "anthropic");
        assert_eq!(first.model.id, "claude");
        assert_eq!(first.model.name, "claude");
        assert_eq!(race.runs[1].model.name, "GPT");
        assert_eq!(race.merge, None);
    }

    #[test]
    fn al_reabrir_la_app_las_corridas_vivas_quedan_fallidas() {
        let race = with_session(&make_race(), 0, "ses-1");
        let recovered = recover_race(&race, "boot-b", 9000);
        assert_eq!(recovered.runs[0].status, RaceRunStatus::Failed);
        assert_eq!(
            recovered.runs[0].error.as_deref(),
            Some("La app se cerró durante la arena.")
        );
        assert_eq!(recovered.runs[0].ended_at, Some(9000));
        assert_eq!(recovered.status, RaceStatus::Finished);
        assert_eq!(recover_race(&race, "boot-a", 9000), race);
    }

    #[test]
    fn normaliza_campos_tolerantes_y_filtra_conflictos() {
        let raw = json!({
            "version": 1,
            "race": {
                "id": "r1",
                "workspaceId": "w1",
                "prompt": "encargo",
                "winnerRunId": "no-existe",
                "runs": [
                    {
                        "id": "r1-run-1",
                        "status": "waiting",
                        "model": { "key": "a/b", "providerID": "a", "id": "b", "name": "B" },
                        "cost": "no-es-numero",
                        "tokens": { "input": 2.9, "output": 3 },
                        "changes": { "files": 4, "additions": "x" },
                        "waitingFor": "otra-cosa",
                        "startedAt": "tampoco"
                    }
                ],
                "merge": {
                    "runId": "r1-run-1",
                    "status": "unknown",
                    "conflicts": ["a.ts", 3, null]
                }
            }
        })
        .to_string();
        let race = parse_race(Some(&raw)).unwrap();
        assert_eq!(race.winner_run_id, None);
        assert_eq!(race.status, RaceStatus::Running);
        let run = &race.runs[0];
        assert_eq!(run.cost, 0.0);
        assert_eq!(run.tokens.input, 2);
        assert_eq!(run.tokens.output, 3);
        assert_eq!(run.changes.as_ref().map(|c| c.files), Some(4));
        assert_eq!(run.changes.as_ref().map(|c| c.additions), Some(0));
        assert_eq!(run.waiting_for, None);
        assert_eq!(run.started_at, None);
        assert_eq!(race.merge, None);

        let raw = json!({
            "version": 1,
            "race": {
                "id": "r1",
                "workspaceId": "w1",
                "prompt": "encargo",
                "runs": [],
                "merge": {
                    "runId": "r1-run-1",
                    "status": "conflict",
                    "conflicts": ["a.ts", 3, null]
                }
            }
        })
        .to_string();
        let race = parse_race(Some(&raw)).unwrap();
        assert_eq!(race.merge.unwrap().conflicts, vec!["a.ts".to_string()]);
    }

    #[test]
    fn rechaza_corridas_sin_campos_obligatorios_o_estado_invalido() {
        for race in [
            json!({ "id": "r", "workspaceId": "w", "prompt": "p", "runs": [{}] }),
            json!({
                "id": "r", "workspaceId": "w", "prompt": "p",
                "runs": [{ "id": "x", "status": "running", "model": { "key": "a" } }]
            }),
            json!({
                "id": "r", "workspaceId": "w", "prompt": "p",
                "runs": [{ "id": "x", "status": "raro", "model": { "key": "a", "providerID": "a", "id": "b" } }]
            }),
        ] {
            let raw = json!({ "version": 1, "race": race }).to_string();
            assert_eq!(parse_race(Some(&raw)), None);
        }
    }

    #[test]
    fn conserva_el_ended_at_al_recuperar_y_no_toca_otro_arranque() {
        let mut race = with_session(&make_race(), 0, "ses-1");
        race.runs[0].ended_at = Some(1500);
        let recovered = recover_race(&race, "boot-b", 9000);
        assert_eq!(recovered.runs[0].ended_at, Some(1500));
        assert_eq!(recover_race(&race, "boot-a", 9000), race);
        let _ = create_race(input());
    }
}
