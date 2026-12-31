//! Constructores de datos de prueba compartidos (equivalentes a
//! `OpenConfApp/src/tests/fixtures.ts`).

use std::collections::BTreeMap;

use crate::core::domain::features::flow::start_feature;
use crate::core::domain::features::model::{
    CreateFeatureInput, FeatureTargetInput, create_feature_draft,
};
use crate::core::model::{Feature, ProfileManifest};

pub fn make_feature_input() -> CreateFeatureInput {
    CreateFeatureInput {
        id: "feat-1".into(),
        name: "Checkout con Stripe".into(),
        kind: "feature".into(),
        brief: Some("Añadir el checkout con Stripe".into()),
        directory: "/data/features/feat-1".into(),
        targets: vec![FeatureTargetInput {
            repo_id: Some("repo-a".into()),
            name: "Web".into(),
            repo_path: "/repos/web".into(),
            ..FeatureTargetInput::default()
        }],
        now: 1000,
        ..CreateFeatureInput::default()
    }
}

pub fn make_feature_with(configure: impl FnOnce(&mut CreateFeatureInput)) -> Feature {
    let mut input = make_feature_input();
    configure(&mut input);
    create_feature_draft(input).expect("borrador válido de prueba")
}

pub fn make_feature() -> Feature {
    make_feature_with(|_| {})
}

pub fn make_started_feature_with(
    configure: impl FnOnce(&mut CreateFeatureInput),
    now: u64,
) -> Feature {
    let draft = make_feature_with(configure);
    start_feature(draft, now).expect("feature iniciada de prueba")
}

pub fn make_started_feature() -> Feature {
    make_started_feature_with(|_| {}, 2000)
}

pub fn make_profile() -> ProfileManifest {
    ProfileManifest {
        id: "implementador".into(),
        name: "Implementador".into(),
        description: String::new(),
        version: 1,
        agents: vec!["implementer".into()],
        skills: Vec::new(),
        mcps: Vec::new(),
        direct_mcps: Vec::new(),
        commands: Vec::new(),
        plugins: Vec::new(),
        plugin_packages: Vec::new(),
        models: Vec::new(),
        model: None,
        model_policy: None,
        provider_discovery: BTreeMap::new(),
        tools: None,
        permissions: Vec::new(),
        agent_filters: BTreeMap::new(),
        created_at: 1,
        updated_at: 1,
    }
}
