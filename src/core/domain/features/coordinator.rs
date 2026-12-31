//! Encargo del coordinador y plantilla de descomposición, portado de
//! `OpenConfApp/src/domain/features/coordinator.ts`.
//!
//! El coordinador es una sesión que solo produce contenido; la app ejecuta.
//! Aquí vive el contrato para que la sesión no tenga que adivinarlo y para
//! poder previsualizarlo en la UI.

use crate::core::domain::features::decomposition::DECOMPOSITION_BLOCK;
use crate::core::domain::features::steps::{StepProfileRef, resolve_step_profile};
use crate::core::model::Feature;

pub const BRIEF_FILE: &str = "BRIEF.md";
pub const DECOMPOSITION_FILE: &str = "DECOMPOSITION.md";
pub const NOTES_FILE: &str = "NOTES.md";

pub use crate::core::model::{FeatureArtifact, FeatureProfileStatus, FeatureRunnerInfo};

/// Perfil mínimo que necesita la resolución del perfil del coordinador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinatorProfile {
    pub id: String,
    pub name: String,
}

/// Identificador de la "sesión" sintética que pinta el chat del coordinador.
pub fn coordinator_workspace_id(feature_id: &str) -> String {
    format!("feature:{feature_id}")
}

pub fn coordinator_scope() -> &'static str {
    "coordinator"
}

/// Perfil del coordinador: el del paso si ya está fijado, luego el que se
/// llama coordinador, luego el perfil por defecto de la app y, si no hay
/// nada, el primero.
pub fn coordinator_profile_id(
    feature: &Feature,
    profiles: &[CoordinatorProfile],
    default_profile_id: Option<&str>,
) -> Option<String> {
    if let Some(coordinate) = feature
        .steps
        .iter()
        .find(|step| step.step_type == "coordinate")
    {
        let refs: Vec<StepProfileRef> = profiles
            .iter()
            .map(|profile| StepProfileRef {
                id: profile.id.clone(),
                name: profile.name.clone(),
            })
            .collect();
        return resolve_step_profile(coordinate, &refs, default_profile_id, None);
    }
    let exists = |id: Option<&str>| {
        id.filter(|value| !value.is_empty())
            .is_some_and(|value| profiles.iter().any(|profile| profile.id == value))
    };
    let named = profiles.iter().find(|profile| {
        let label = format!("{} {}", profile.id, profile.name).to_lowercase();
        label.contains("coordinador") || label.contains("coordinator")
    });
    if let Some(profile) = named {
        return Some(profile.id.clone());
    }
    if exists(default_profile_id) {
        return default_profile_id.map(str::to_string);
    }
    profiles.first().map(|profile| profile.id.clone())
}

fn target_line(feature: &Feature) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(root) = &feature.root {
        lines.push(format!(
            "- Metarepo {}: {}/{} · rama {} · base {}",
            root.name, feature.directory, root.relative_path, root.branch, root.base_branch
        ));
    }
    for target in &feature.targets {
        let scopes = target
            .scopes
            .iter()
            .map(|scope| scope.path.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "- {} (targetId: {}): {}/{} · scopes {} · rama {} · base {}",
            target.name,
            target.id,
            feature.directory,
            target.relative_path,
            scopes,
            target.branch,
            target.base_branch
        ));
    }
    lines
}

/// Encargo completo para la sesión del coordinador; `None` en flujos rápidos.
pub fn coordinator_prompt(feature: &Feature) -> Option<String> {
    if feature.flow == "fast" {
        return None;
    }

    let brief = feature.brief.trim();
    let mut lines = vec![
        format!(
            "Eres el coordinador de la feature «{}» ({}).",
            feature.name, feature.id
        ),
        String::new(),
        "No editas código, no haces commit ni push y no creas sesiones.".into(),
        "Solo decides contenido: alcance, orden y riesgos. La app ejecuta los pasos.".into(),
        "No ejecutes comandos shell, tests ni herramientas de navegación: no leas ni explores"
            .into(),
        "el código del worktree. Esa investigación es del paso recon. Tu única acción es".into(),
        "escribir o editar DECOMPOSITION.md en la ruta indicada y terminar.".into(),
        String::new(),
        "## Objetivo".into(),
        if brief.is_empty() {
            "(sin brief)".into()
        } else {
            brief.to_string()
        },
    ];

    if let Some(issue) = &feature.issue {
        let mut issue_line = format!("Issue: #{} — {}", issue.number, issue.title);
        if let Some(url) = issue.url.as_deref().filter(|url| !url.is_empty()) {
            issue_line.push('\n');
            issue_line.push_str(url);
        }
        lines.push(String::new());
        lines.push(issue_line);
    }

    lines.push(String::new());
    lines.push("## Repos y scopes".into());
    lines.extend(target_line(feature));

    lines.push(String::new());
    lines.push(format!("## Entregable: {DECOMPOSITION_FILE}"));
    lines.push(format!(
        "Escribe el artefacto con la herramienta de escritura en: {}/{DECOMPOSITION_FILE}",
        feature.directory
    ));
    lines.push("Usa esta plantilla tal cual y rellena solo las secciones; la propuesta final".into());
    lines.push("ya incluye los targetId y scopes actuales:".into());
    lines.push(String::new());
    lines.push(decomposition_template(feature));
    lines.push(String::new());
    lines.push("`requestTargets` crea el worktree de un repo que faltaba; `proposeSteps` fija".into());
    lines.push("los scopes de cada target. La app expande recon, plan, implementación y".into());
    lines.push("verificación, y el usuario aprueba la descomposición en la UI.".into());
    lines.push("Si el alcance actual es correcto, conserva el bloque".into());
    lines.push(format!(
        "```{DECOMPOSITION_BLOCK} de la plantilla sin inventar ids ni herramientas."
    ));
    lines.push("No llames a herramientas que no existan: al aprobar, la app ejecuta".into());
    lines.push("`feature.propose_steps` y `feature.request_target` con esa propuesta.".into());
    Some(lines.join("\n"))
}

/// Esqueleto para que el coordinador (o el usuario) lo rellene.
pub fn decomposition_template(feature: &Feature) -> String {
    let mut lines = vec![
        format!("# Descomposición — {}", feature.name),
        String::new(),
        "## Targets y scopes".into(),
    ];

    if let Some(root) = &feature.root {
        lines.push(format!(
            "- Metarepo {} (`{}`)",
            root.name, root.relative_path
        ));
    }
    for target in &feature.targets {
        let scopes = target
            .scopes
            .iter()
            .map(|scope| scope.path.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "- {} (`{}`): {}",
            target.name, target.relative_path, scopes
        ));
    }

    lines.push(String::new());
    lines.push("## Brief por scope".into());
    for target in &feature.targets {
        for scope in &target.scopes {
            let where_text = if scope.path == "." {
                target.name.clone()
            } else {
                format!("{} · {}", target.name, scope.path)
            };
            lines.push(format!("### {where_text}"));
            lines.push("- Qué investigar:".into());
            lines.push("- Criterios de aceptación:".into());
            lines.push(String::new());
        }
    }

    lines.push("## Orden y dependencias".into());
    lines.push(String::new());
    lines.push("## Riesgos".into());
    lines.push(String::new());
    lines.push("## Verificación".into());
    lines.push(String::new());

    lines.push("## Propuesta para la app".into());
    lines.push(String::new());
    lines.push(format!("```{DECOMPOSITION_BLOCK}"));
    lines.push("{".into());
    lines.push("  \"requestTargets\": [],".into());
    lines.push("  \"proposeSteps\": [".into());
    for (index, target) in feature.targets.iter().enumerate() {
        let comma = if index + 1 < feature.targets.len() { "," } else { "" };
        let paths: Vec<&str> = target
            .scopes
            .iter()
            .map(|scope| scope.path.as_str())
            .collect();
        let scopes = serde_json::to_string(&paths).unwrap_or_else(|_| "[]".into());
        lines.push(format!(
            "    {{ \"targetId\": \"{}\", \"scopes\": {scopes} }}{comma}",
            target.id
        ));
    }
    lines.push("  ]".into());
    lines.push("}".into());
    lines.push("```".into());
    lines.push(String::new());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::features::decomposition::parse_decomposition;
    use crate::core::domain::features::model::{
        FeatureRootInput, FeatureTargetInput,
    };
    use crate::core::domain::features::test_support::{
        make_feature_with, make_started_feature_with,
    };
    use crate::core::model::{FeatureStep, IssueRef};

    fn draft_with(configure: impl FnOnce(&mut crate::core::domain::features::model::CreateFeatureInput)) -> Feature {
        make_feature_with(|input| {
            input.name = "Checkout con Stripe".into();
            input.brief = Some("Cobrar con Stripe en el checkout".into());
            input.root = Some(FeatureRootInput {
                repo_id: Some("main".into()),
                name: "Main".into(),
                repo_path: "/repos/main".into(),
                ..Default::default()
            });
            input.targets = vec![FeatureTargetInput {
                repo_id: Some("front".into()),
                name: "Front".into(),
                repo_path: "/repos/front".into(),
                scopes: vec!["front".into()],
                ..Default::default()
            }];
            input.now = 1;
            configure(input);
        })
    }

    fn draft() -> Feature {
        draft_with(|_| {})
    }

    fn started() -> Feature {
        make_started_feature_with(
            |input| {
                input.name = "Checkout con Stripe".into();
                input.root = Some(FeatureRootInput {
                    repo_id: Some("main".into()),
                    name: "Main".into(),
                    repo_path: "/repos/main".into(),
                    ..Default::default()
                });
                input.targets = vec![FeatureTargetInput {
                    repo_id: Some("front".into()),
                    name: "Front".into(),
                    repo_path: "/repos/front".into(),
                    scopes: vec!["front".into()],
                    ..Default::default()
                }];
            },
            2,
        )
    }

    #[test]
    fn fast_flow_has_no_coordinator() {
        assert!(coordinator_prompt(&draft_with(|input| input.kind = "hotfix".into())).is_none());
    }

    #[test]
    fn prompt_includes_goal_repos_scopes_and_contract() {
        let feature = draft_with(|input| {
            input.issue = Some(IssueRef {
                number: 12,
                title: "Cobro roto".into(),
                url: Some("https://example.com/12".into()),
                body: None,
            });
        });
        let prompt = coordinator_prompt(&feature).unwrap();

        assert!(prompt.contains("«Checkout con Stripe»"));
        assert!(prompt.contains("Cobrar con Stripe en el checkout"));
        assert!(prompt.contains("Issue: #12 — Cobro roto"));
        assert!(prompt.contains("Metarepo Main"));
        assert!(prompt.contains("scopes front"));
        assert!(prompt.contains("DECOMPOSITION.md"));
        assert!(prompt.contains("feature.propose_steps"));
        assert!(prompt.contains("no creas sesiones"));
    }

    #[test]
    fn prompt_includes_real_target_ids_template_and_forbids_shell() {
        let feature = draft();
        let prompt = coordinator_prompt(&feature).unwrap();
        let target_id = feature.targets[0].id.clone();

        assert!(prompt.contains(&format!("targetId: {target_id}")));
        assert!(prompt.contains("# Descomposición — Checkout con Stripe"));
        assert!(prompt.contains(&format!("\"targetId\": \"{target_id}\"")));
        assert!(prompt.contains("No ejecutes comandos shell"));
        assert!(prompt.contains("Tu única acción es"));
        assert!(prompt.contains("Escribe el artefacto con la herramienta de escritura"));

        let parsed = parse_decomposition(&decomposition_template(&feature)).unwrap();
        assert_eq!(parsed.propose_steps.len(), 1);
        assert_eq!(parsed.propose_steps[0].target_id, target_id);
        assert_eq!(parsed.propose_steps[0].scopes, Some(vec!["front".into()]));
    }

    #[test]
    fn template_lists_each_scope_and_sections() {
        let template = decomposition_template(&draft());

        assert!(template.contains("# Descomposición — Checkout con Stripe"));
        assert!(template.contains("### Front · front"));
        assert!(template.contains("## Orden y dependencias"));
        assert!(template.contains("## Verificación"));
        assert!(template.contains("- Criterios de aceptación:"));
    }

    #[test]
    fn profile_id_prioritizes_step_then_coordinator_name() {
        let profiles = vec![
            CoordinatorProfile {
                id: "front".into(),
                name: "Front".into(),
            },
            CoordinatorProfile {
                id: "coord".into(),
                name: "Coordinador barato".into(),
            },
            CoordinatorProfile {
                id: "back".into(),
                name: "Back".into(),
            },
        ];
        let base = started();
        assert_eq!(
            coordinator_profile_id(&base, &profiles, Some("back")).as_deref(),
            Some("coord")
        );

        let explicit = Feature {
            steps: base
                .steps
                .iter()
                .map(|step| {
                    if step.step_type == "coordinate" {
                        FeatureStep {
                            profile_id: Some("front".into()),
                            ..step.clone()
                        }
                    } else {
                        step.clone()
                    }
                })
                .collect(),
            ..base
        };
        assert_eq!(
            coordinator_profile_id(&explicit, &profiles, Some("back")).as_deref(),
            Some("front")
        );
    }

    #[test]
    fn profile_id_falls_back_to_default_and_first() {
        let profiles = vec![
            CoordinatorProfile {
                id: "front".into(),
                name: "Front".into(),
            },
            CoordinatorProfile {
                id: "back".into(),
                name: "Back".into(),
            },
        ];
        let base = started();
        assert_eq!(
            coordinator_profile_id(&base, &profiles, Some("back")).as_deref(),
            Some("back")
        );
        let solo = vec![CoordinatorProfile {
            id: "solo".into(),
            name: "Solo".into(),
        }];
        assert_eq!(
            coordinator_profile_id(&base, &solo, None).as_deref(),
            Some("solo")
        );
        assert_eq!(coordinator_profile_id(&base, &[], None), None);
    }

    #[test]
    fn profile_id_uses_named_profile_without_coordinate_step() {
        let mut feature = started();
        feature.steps.retain(|step| step.step_type != "coordinate");
        let profiles = vec![
            CoordinatorProfile {
                id: "front".into(),
                name: "Front".into(),
            },
            CoordinatorProfile {
                id: "x".into(),
                name: "MY COORDINATOR".into(),
            },
        ];
        assert_eq!(
            coordinator_profile_id(&feature, &profiles, Some("front")).as_deref(),
            Some("x")
        );
        assert_eq!(
            coordinator_workspace_id("feat-1"),
            "feature:feat-1"
        );
        assert_eq!(coordinator_scope(), "coordinator");
    }
}
