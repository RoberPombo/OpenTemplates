//! Etiquetas y textos de confirmación de la carrera, portados de
//! `OpenConfApp/src/domain/race/labels.ts`. Solo formatea estado ya resuelto;
//! no lo modifica ni depende de React.

use super::state::{Race, RaceMerge, RaceMergeStatus, RaceRun, RaceRunStatus, RaceStatus};

pub fn run_status_label(run: &RaceRun) -> &'static str {
    match run.status {
        RaceRunStatus::Preparing => "preparando",
        RaceRunStatus::Running => "ejecutando",
        RaceRunStatus::Waiting => "esperando respuesta",
        RaceRunStatus::Succeeded => "terminada",
        RaceRunStatus::Failed => "fallida",
        RaceRunStatus::Discarded => "descartada",
        RaceRunStatus::Winner => "ganadora",
    }
}

pub fn race_status_label(status: RaceStatus) -> &'static str {
    match status {
        RaceStatus::Running => "en curso",
        RaceStatus::Finished => "terminada",
        RaceStatus::Settled => "ganadora elegida",
    }
}

fn has_worktree(run: &RaceRun) -> bool {
    run.worktree
        .as_deref()
        .is_some_and(|worktree| !worktree.is_empty())
}

/// Mensaje de confirmación antes de quedarse con una corrida.
pub fn winner_confirm_text(race: &Race, run: &RaceRun) -> String {
    let losers: Vec<&RaceRun> = race.runs.iter().filter(|item| item.id != run.id).collect();
    let worktrees = losers
        .iter()
        .filter(|item| item.worktree.is_some())
        .count();
    let sessions = losers
        .iter()
        .filter(|item| item.session_id.is_some())
        .count();
    let mut parts = vec![format!(
        "¿Quedarte con {} y descartar las otras {} corridas?",
        run.model.name,
        losers.len()
    )];
    if has_worktree(run) {
        parts.push(
            "Sus cambios se aplicarán al workspace y quedarán preparados para que los revises y commitees; no se creará ningún commit.".to_string(),
        );
    }
    if sessions > 0 {
        parts.push(format!(
            "Se cerrarán {sessions} sesión(es) de las perdedoras."
        ));
    }
    if worktrees > 0 {
        parts.push(format!(
            "Se eliminarán {worktrees} worktree(s) de las perdedoras conservando su rama base; sus cambios sin commitear se perderán."
        ));
    }
    format!(
        "{} El worktree y la sesión de la ganadora se conservan.",
        parts.join(" ")
    )
}

pub fn merge_status_label(merge: &RaceMerge) -> &'static str {
    match merge.status {
        RaceMergeStatus::Merged => "Ganadora fusionada en el workspace",
        RaceMergeStatus::Empty => "La ganadora no tenía cambios que fusionar",
        RaceMergeStatus::Conflict => "La fusión chocó con cambios del workspace",
        RaceMergeStatus::Failed => "La fusión falló",
    }
}

pub fn discard_confirm_text(run: &RaceRun) -> String {
    let where_ = if has_worktree(run) {
        " Se eliminará su worktree (la rama base no se toca) y se perderán los cambios sin commitear."
    } else {
        " Se cerrará su sesión."
    };
    format!("¿Descartar la corrida de {}?{}", run.model.name, where_)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::race::state::{
        FinishRunInput, PrepareRunPatch, RaceMergeStatus, RaceRunStatus, RaceStatus, create_race,
        finish_run, prepare_run, start_run,
    };
    use crate::core::domain::race::test_support::{input, make_race, with_session};

    #[test]
    fn traduce_cada_estado_de_corrida_y_de_carrera() {
        let race = make_race();
        let run = race.runs[0].clone();
        let labels = [
            (RaceRunStatus::Preparing, "preparando"),
            (RaceRunStatus::Running, "ejecutando"),
            (RaceRunStatus::Waiting, "esperando respuesta"),
            (RaceRunStatus::Succeeded, "terminada"),
            (RaceRunStatus::Failed, "fallida"),
            (RaceRunStatus::Discarded, "descartada"),
            (RaceRunStatus::Winner, "ganadora"),
        ];
        for (status, label) in labels {
            let mut candidate = run.clone();
            candidate.status = status;
            assert_eq!(run_status_label(&candidate), label);
        }
        assert_eq!(race_status_label(RaceStatus::Running), "en curso");
        assert_eq!(race_status_label(RaceStatus::Finished), "terminada");
        assert_eq!(race_status_label(RaceStatus::Settled), "ganadora elegida");
    }

    fn finished_race() -> Race {
        let mut race = make_race();
        race = with_session(&race, 0, "ses-a");
        race = with_session(&race, 1, "ses-b");
        let first = race.runs[0].id.clone();
        let second = race.runs[1].id.clone();
        race = finish_run(
            &race,
            &first,
            &FinishRunInput {
                cost: Some(1.0),
                ..Default::default()
            },
            3000,
        );
        race = finish_run(
            &race,
            &second,
            &FinishRunInput {
                cost: Some(2.0),
                ..Default::default()
            },
            3000,
        );
        race
    }

    #[test]
    fn el_mensaje_de_confirmacion_nombra_perdedoras_y_worktrees() {
        let race = finished_race();
        let message = winner_confirm_text(&race, &race.runs[0]);
        assert!(message.contains("Claude"), "{message}");
        assert!(message.contains("1 corridas"), "{message}");
        assert!(message.contains("worktree"), "{message}");
        assert!(message.contains("rama base"), "{message}");
    }

    #[test]
    fn descartar_avisa_del_worktree_o_de_la_sesion() {
        let race = finished_race();
        assert!(
            discard_confirm_text(&race.runs[0]).contains("Se eliminará su worktree"),
            "{}",
            discard_confirm_text(&race.runs[0])
        );
        let prepared = prepare_run(
            &race,
            &race.runs[1].id,
            PrepareRunPatch {
                directory: "/repo".into(),
                worktree: None,
            },
        );
        assert_eq!(
            discard_confirm_text(&prepared.runs[1]),
            "¿Descartar la corrida de GPT? Se cerrará su sesión."
        );
    }

    #[test]
    fn etiquetas_de_fusion_y_textos_sin_worktree() {
        for (status, label) in [
            (
                RaceMergeStatus::Merged,
                "Ganadora fusionada en el workspace",
            ),
            (
                RaceMergeStatus::Empty,
                "La ganadora no tenía cambios que fusionar",
            ),
            (
                RaceMergeStatus::Conflict,
                "La fusión chocó con cambios del workspace",
            ),
            (RaceMergeStatus::Failed, "La fusión falló"),
        ] {
            let merge = RaceMerge {
                run_id: "race-1-run-1".into(),
                status,
                files: 0,
                additions: 0,
                deletions: 0,
                conflicts: Vec::new(),
                message: None,
                at: 0,
            };
            assert_eq!(merge_status_label(&merge), label);
        }

        let race = make_race();
        let message = winner_confirm_text(&race, &race.runs[0]);
        assert!(!message.contains("Sus cambios se aplicarán"), "{message}");
        assert!(message.contains("El worktree y la sesión de la ganadora se conservan."));

        // El estado descartado y el arranque reaprovechan los constructores.
        let _ = create_race(input());
        let mut run = race.runs[0].clone();
        run.worktree = None;
        run.session_id = Some("ses-1".into());
        assert!(discard_confirm_text(&run).contains("Se cerrará su sesión."));
        let started = start_run(&race, &race.runs[0].id, "ses-1", 2000);
        assert_eq!(started.runs[0].session_id.as_deref(), Some("ses-1"));
    }
}
