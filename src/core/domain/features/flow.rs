//! Expansión del flujo de una feature a pasos concretos, portado de
//! `OpenConfApp/src/domain/features/flow.ts`.
//!
//! La receta es la misma para todos los tipos; lo que cambia es qué pasos
//! entran (`standard` o `fast`) y el fan-out por `targets × scopes`.

use crate::core::domain::features::model::confirm_feature;
use crate::core::model::{Feature, FeatureScope, FeatureStep, FeatureTarget};

pub const STANDARD_STEPS: [&str; 6] = [
    "coordinate",
    "recon",
    "plan",
    "implement",
    "verify",
    "integrate",
];

pub const FAST_STEPS: [&str; 3] = ["implement", "verify", "integrate"];

pub fn step_id(
    feature_id: &str,
    step_type: &str,
    target_id: Option<&str>,
    scope_id: Option<&str>,
) -> String {
    match (
        target_id.filter(|value| !value.is_empty()),
        scope_id.filter(|value| !value.is_empty()),
    ) {
        (Some(target), Some(scope)) => format!("{feature_id}:{step_type}:{target}:{scope}"),
        _ => format!("{feature_id}:{step_type}"),
    }
}

fn scopes_of(target: &FeatureTarget) -> Vec<FeatureScope> {
    if target.scopes.is_empty() {
        vec![FeatureScope {
            id: "scope-root".into(),
            path: ".".into(),
        }]
    } else {
        target.scopes.clone()
    }
}

/// Genera el grafo de pasos. No lo guarda: `start_feature` confirma y expande.
/// Las dependencias son explícitas para que la app pueda avanzar el grafo.
pub fn expand_steps(feature: &Feature) -> Vec<FeatureStep> {
    let mut steps = Vec::new();
    let coordinate_id = step_id(&feature.id, "coordinate", None, None);

    let mut push = |step_type: &str,
                    target: Option<&FeatureTarget>,
                    scope: Option<&FeatureScope>,
                    depends_on: Vec<String>| {
        steps.push(FeatureStep {
            id: step_id(
                &feature.id,
                step_type,
                target.map(|item| item.id.as_str()),
                scope.map(|item| item.id.as_str()),
            ),
            step_type: step_type.to_string(),
            target_id: target.map(|item| item.id.clone()),
            scope_id: scope.map(|item| item.id.clone()),
            profile_id: None,
            agent_id: None,
            depends_on,
            status: "pending".into(),
            session_id: None,
            context_hash: None,
        });
    };

    if feature.flow == "standard" {
        push("coordinate", None, None, Vec::new());
    }

    let mut verify_ids = Vec::new();

    for target in &feature.targets {
        let scopes = scopes_of(target);
        for scope in &scopes {
            let recon_id = step_id(
                &feature.id,
                "recon",
                Some(&target.id),
                Some(&scope.id),
            );
            let plan_id = step_id(
                &feature.id,
                "plan",
                Some(&target.id),
                Some(&scope.id),
            );
            let implement_id = step_id(
                &feature.id,
                "implement",
                Some(&target.id),
                Some(&scope.id),
            );
            let verify_id = step_id(
                &feature.id,
                "verify",
                Some(&target.id),
                Some(&scope.id),
            );

            if feature.flow == "standard" {
                push("recon", Some(target), Some(scope), vec![coordinate_id.clone()]);
                push("plan", Some(target), Some(scope), vec![recon_id]);
                push("implement", Some(target), Some(scope), vec![plan_id]);
            } else {
                push("implement", Some(target), Some(scope), Vec::new());
            }
            push("verify", Some(target), Some(scope), vec![implement_id]);
            verify_ids.push(verify_id);
        }
    }

    push("integrate", None, None, verify_ids);
    steps
}

/// Confirma el alcance y genera los pasos. Es el arranque de una feature.
pub fn start_feature(feature: Feature, now: u64) -> Result<Feature, String> {
    let confirmed = confirm_feature(feature, now)?;
    let steps = expand_steps(&confirmed);
    Ok(Feature {
        steps,
        updated_at: now,
        ..confirmed
    })
}

/// Pasos pendientes cuyas dependencias ya están `done`.
pub fn ready_steps(feature: &Feature) -> Vec<&FeatureStep> {
    let done: std::collections::HashSet<&str> = feature
        .steps
        .iter()
        .filter(|step| step.status == "done")
        .map(|step| step.id.as_str())
        .collect();
    feature
        .steps
        .iter()
        .filter(|step| {
            step.status == "pending"
                && step
                    .depends_on
                    .iter()
                    .all(|id| done.contains(id.as_str()))
        })
        .collect()
}

fn step_label_text(step_type: &str) -> &'static str {
    match step_type {
        "coordinate" => "Coordinación",
        "recon" => "Investigación",
        "plan" => "Plan",
        "implement" => "Implementación",
        "verify" => "Verificación",
        "integrate" => "Integración",
        _ => "",
    }
}

pub fn step_label(feature: &Feature, step: &FeatureStep) -> String {
    let label = step_label_text(&step.step_type);
    let Some(target) = feature
        .targets
        .iter()
        .find(|item| step.target_id.as_deref() == Some(item.id.as_str()))
    else {
        return label.to_string();
    };
    let scope = target
        .scopes
        .iter()
        .find(|item| step.scope_id.as_deref() == Some(item.id.as_str()));
    let where_text = match scope {
        Some(scope) if scope.path != "." => format!("{} · {}", target.name, scope.path),
        _ => target.name.clone(),
    };
    format!("{label} · {where_text}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::features::model::transition_step;
    use crate::core::domain::features::test_support::{
        make_feature, make_feature_with, make_started_feature, make_started_feature_with,
    };
    use crate::core::domain::features::model::FeatureTargetInput;

    fn types(feature: &Feature) -> Vec<&str> {
        feature
            .steps
            .iter()
            .map(|step| step.step_type.as_str())
            .collect()
    }

    fn move_step(feature: Feature, step_type: &str, to: &str) -> Feature {
        let id = feature
            .steps
            .iter()
            .find(|step| step.step_type == step_type)
            .unwrap()
            .id
            .clone();
        transition_step(feature, &id, to, 3000).unwrap()
    }

    #[test]
    fn start_confirms_and_expands_one_repo_to_six_steps() {
        let feature = start_feature(make_feature(), 2000).unwrap();

        assert_eq!(feature.status, "confirmed");
        assert_eq!(
            types(&feature),
            vec!["coordinate", "recon", "plan", "implement", "verify", "integrate"]
        );
        let unique: std::collections::HashSet<&str> = feature
            .steps
            .iter()
            .map(|step| step.id.as_str())
            .collect();
        assert_eq!(unique.len(), feature.steps.len());

        let by_type = |kind: &str| {
            feature
                .steps
                .iter()
                .find(|step| step.step_type == kind)
                .unwrap()
        };
        assert_eq!(
            by_type("integrate").depends_on,
            vec![by_type("verify").id.clone()]
        );
        assert_eq!(
            by_type("recon").depends_on,
            vec![by_type("coordinate").id.clone()]
        );
        assert!(by_type("coordinate").depends_on.is_empty());
        assert_eq!(
            by_type("plan").depends_on,
            vec![by_type("recon").id.clone()]
        );
        assert_eq!(
            by_type("implement").depends_on,
            vec![by_type("plan").id.clone()]
        );
        assert_eq!(
            by_type("verify").depends_on,
            vec![by_type("implement").id.clone()]
        );
    }

    #[test]
    fn two_scopes_fan_out_recon_plan_implement_and_verify() {
        let feature = start_feature(
            make_feature_with(|input| {
                input.targets = vec![FeatureTargetInput {
                    repo_id: None,
                    name: "B".into(),
                    repo_path: "/b".into(),
                    scopes: vec!["front".into(), "back".into()],
                    ..Default::default()
                }];
            }),
            2000,
        )
        .unwrap();

        assert_eq!(feature.steps.len(), 10);
        for kind in ["recon", "plan", "implement", "verify"] {
            assert_eq!(
                feature
                    .steps
                    .iter()
                    .filter(|step| step.step_type == kind)
                    .count(),
                2
            );
        }
        let integrate = feature
            .steps
            .iter()
            .find(|step| step.step_type == "integrate")
            .unwrap();
        assert_eq!(integrate.depends_on.len(), 2);
    }

    #[test]
    fn fast_flow_only_has_implement_verify_integrate() {
        let feature = start_feature(
            make_feature_with(|input| input.kind = "hotfix".into()),
            2000,
        )
        .unwrap();
        assert_eq!(feature.flow, "fast");
        assert_eq!(types(&feature), vec!["implement", "verify", "integrate"]);
        assert!(feature.steps[0].depends_on.is_empty());
    }

    #[test]
    fn start_rejects_missing_brief() {
        assert_eq!(
            start_feature(
                make_feature_with(|input| input.brief = Some(" ".into())),
                2
            )
            .unwrap_err(),
            "Describe la feature antes de confirmarla."
        );
    }

    #[test]
    fn ready_steps_follow_dependencies_and_plan_gate() {
        let feature = make_started_feature();
        let ready_types = |feature: &Feature| -> Vec<String> {
            ready_steps(feature)
                .iter()
                .map(|step| step.step_type.clone())
                .collect()
        };
        assert_eq!(ready_types(&feature), vec!["coordinate"]);

        let feature = move_step(feature, "coordinate", "done");
        assert_eq!(feature.status, "running");
        assert_eq!(ready_types(&feature), vec!["recon"]);

        let feature = move_step(feature, "recon", "done");
        assert_eq!(ready_types(&feature), vec!["plan"]);

        let feature = move_step(feature, "plan", "running");
        let feature = move_step(feature, "plan", "awaiting-review");
        assert!(ready_steps(&feature).is_empty());

        let feature = move_step(feature, "plan", "done");
        assert_eq!(ready_types(&feature), vec!["implement"]);
    }

    #[test]
    fn fast_flow_has_implement_ready_at_start() {
        let feature = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let ready: Vec<&str> = ready_steps(&feature)
            .iter()
            .map(|step| step.step_type.as_str())
            .collect();
        assert_eq!(ready, vec!["implement"]);
    }

    #[test]
    fn expand_is_deterministic_and_leaves_steps_pending() {
        let feature = make_feature();
        let first = expand_steps(&feature);
        let second = expand_steps(&feature);
        assert_eq!(first, second);
        assert!(first.iter().all(|step| step.status == "pending"));
    }

    #[test]
    fn labels_and_step_ids() {
        let feature = make_started_feature_with(
            |input| {
                input.targets = vec![FeatureTargetInput {
                    repo_id: None,
                    name: "B".into(),
                    repo_path: "/b".into(),
                    scopes: vec!["front".into()],
                    ..Default::default()
                }];
            },
            2000,
        );
        let plan = feature
            .steps
            .iter()
            .find(|step| step.step_type == "plan")
            .unwrap();
        assert_eq!(step_label(&feature, plan), "Plan · B · front");

        let feature = make_started_feature();
        let coordinate = feature
            .steps
            .iter()
            .find(|step| step.step_type == "coordinate")
            .unwrap();
        assert_eq!(step_label(&feature, coordinate), "Coordinación");
        let implement = feature
            .steps
            .iter()
            .find(|step| step.step_type == "implement")
            .unwrap();
        assert_eq!(step_label(&feature, implement), "Implementación · Web");

        assert_eq!(
            step_id("f", "plan", Some("t"), Some("s")),
            "f:plan:t:s"
        );
        assert_eq!(step_id("f", "coordinate", None, None), "f:coordinate");
    }
}
