//! Constructores de datos de prueba compartidos por los tests de race.

use super::state::{
    CreateRaceInput, FinishRunInput, PrepareRunPatch, Race, RaceModelRef, create_race, finish_run,
    prepare_run, start_run,
};

pub fn model(key: &str, provider_id: &str, id: &str, name: &str) -> RaceModelRef {
    RaceModelRef {
        key: key.into(),
        provider_id: provider_id.into(),
        id: id.into(),
        name: name.into(),
    }
}

pub fn models() -> Vec<RaceModelRef> {
    vec![
        model("anthropic/claude", "anthropic", "claude", "Claude"),
        model("openai/gpt", "openai", "gpt", "GPT"),
        model("google/gemini", "google", "gemini", "Gemini"),
    ]
}

pub fn input() -> CreateRaceInput {
    CreateRaceInput {
        id: "race-1".into(),
        workspace_id: "w1".into(),
        prompt: "Añade validación y tests".into(),
        agent: Some("build".into()),
        use_worktrees: true,
        boot_id: Some("boot-a".into()),
        models: models().into_iter().take(2).collect(),
        base_directory: "/repo".into(),
        base_branch: Some("main".into()),
        now: Some(1000),
    }
}

pub fn input_with(configure: impl FnOnce(&mut CreateRaceInput)) -> CreateRaceInput {
    let mut value = input();
    configure(&mut value);
    value
}

pub fn make_race() -> Race {
    create_race(input()).expect("carrera de prueba válida")
}

pub fn make_race_with(configure: impl FnOnce(&mut CreateRaceInput)) -> Race {
    create_race(input_with(configure)).expect("carrera de prueba válida")
}

pub fn with_session(race: &Race, index: usize, session_id: &str) -> Race {
    let run_id = race.runs[index].id.clone();
    let directory = format!("/worktrees/run-{}", index + 1);
    let prepared = prepare_run(
        race,
        &run_id,
        PrepareRunPatch {
            directory: directory.clone(),
            worktree: Some(directory),
        },
    );
    start_run(&prepared, &run_id, session_id, 2000)
}

pub fn finished_race() -> Race {
    let mut race = with_session(&make_race(), 0, "ses-a");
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
    finish_run(
        &race,
        &second,
        &FinishRunInput {
            cost: Some(2.0),
            ..Default::default()
        },
        3000,
    )
}
