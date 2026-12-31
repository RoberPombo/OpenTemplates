//! Descomposición del coordinador, portada de
//! `OpenConfApp/src/domain/features/decomposition.ts`.
//!
//! La sesión escribe `DECOMPOSITION.md` con un bloque `feature-decomposition`;
//! aquí se valida y se aplica a la feature.

use serde_json::Value;

use crate::core::domain::features::flow::expand_steps;
use crate::core::domain::features::model::{
    DEFAULT_BASE_BRANCH, SUBMODULES_DIR, branch_name, join_path, scope_id,
};
use crate::core::domain::shared::paths::slugify;
use crate::core::model::{Feature, FeatureScope, FeatureStep, FeatureTarget};

pub const DECOMPOSITION_BLOCK: &str = "feature-decomposition";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecompositionTargetRequest {
    pub name: String,
    pub repo_id: Option<String>,
    pub repo_path: String,
    pub base_branch: String,
    pub relative_path: Option<String>,
    pub scopes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecompositionStepRequest {
    pub target_id: String,
    pub scopes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecompositionProposal {
    pub request_targets: Vec<DecompositionTargetRequest>,
    pub propose_steps: Vec<DecompositionStepRequest>,
}

#[derive(Debug, Clone)]
pub struct DecompositionOutcome {
    pub feature: Feature,
    /// Targets nuevos; sus worktrees aún hay que provisionarlos.
    pub added_target_ids: Vec<String>,
}

fn string_value(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn string_list(value: &Value) -> Option<Vec<String>> {
    let items = value.as_array()?;
    let mut result = Vec::with_capacity(items.len());
    for item in items {
        result.push(item.as_str()?.to_string());
    }
    Some(result)
}

/// Localiza el bloque de propuesta dentro del markdown.
pub fn decomposition_block(content: &str) -> Option<String> {
    let marker = format!("```{DECOMPOSITION_BLOCK}");
    let start = content.find(&marker)?;
    let after_marker = start + marker.len();
    let newline = content[after_marker..].find('\n')? + after_marker;
    let capture_start = newline + 1;
    let end = content[capture_start..].find("```")? + capture_start;
    Some(content[capture_start..end].trim().to_string())
}

/// Lee y valida la propuesta; cualquier duda se devuelve como error legible.
pub fn parse_decomposition(content: &str) -> Result<DecompositionProposal, String> {
    let raw = match decomposition_block(content) {
        Some(raw) if !raw.is_empty() => raw,
        _ => {
            return Err(format!(
                "Falta el bloque ```{DECOMPOSITION_BLOCK} en DECOMPOSITION.md. \
                 La app no puede aplicar una descomposición sin él."
            ));
        }
    };
    let parsed: Value = serde_json::from_str(&raw).map_err(|error| {
        format!("El bloque {DECOMPOSITION_BLOCK} no es JSON válido: {error}")
    })?;
    let Some(object) = parsed.as_object() else {
        return Err(format!(
            "El bloque {DECOMPOSITION_BLOCK} debe ser un objeto JSON."
        ));
    };

    let raw_targets: &[Value] = match object.get("requestTargets") {
        None | Some(Value::Null) => &[],
        Some(Value::Array(items)) => items,
        Some(_) => return Err("`requestTargets` debe ser una lista.".into()),
    };
    let mut request_targets = Vec::with_capacity(raw_targets.len());
    for item in raw_targets {
        let Some(target) = item.as_object() else {
            return Err("Cada entrada de `requestTargets` debe ser un objeto.".into());
        };
        let name = string_value(target.get("name"));
        let repo_path = string_value(target.get("repoPath"));
        let (Some(name), Some(repo_path)) = (name, repo_path) else {
            return Err("Cada target nuevo necesita `name` y `repoPath`.".into());
        };
        let base_branch = string_value(target.get("baseBranch"))
            .unwrap_or_else(|| DEFAULT_BASE_BRANCH.to_string());
        let relative_path = string_value(target.get("relativePath"));
        let scopes = match target.get("scopes") {
            None => vec![".".to_string()],
            Some(value) => string_list(value).ok_or_else(|| {
                format!("Target «{name}»: `scopes` debe ser una lista de rutas.")
            })?,
        };
        if let Some(scope_error) = validate_scopes(&scopes) {
            return Err(format!("Target «{name}»: {scope_error}"));
        }
        request_targets.push(DecompositionTargetRequest {
            name,
            repo_id: string_value(target.get("repoId")),
            repo_path,
            base_branch,
            relative_path,
            scopes,
        });
    }

    let raw_steps: &[Value] = match object.get("proposeSteps") {
        None | Some(Value::Null) => &[],
        Some(Value::Array(items)) => items,
        Some(_) => return Err("`proposeSteps` debe ser una lista.".into()),
    };
    let mut propose_steps = Vec::with_capacity(raw_steps.len());
    for item in raw_steps {
        let Some(step) = item.as_object() else {
            return Err("Cada entrada de `proposeSteps` debe ser un objeto.".into());
        };
        let Some(target_id) = string_value(step.get("targetId")) else {
            return Err("Cada entrada de `proposeSteps` necesita `targetId`.".into());
        };
        let scopes = match step.get("scopes") {
            None => None,
            Some(value) => Some(string_list(value).ok_or_else(|| {
                format!("Target «{target_id}»: `scopes` debe ser una lista de rutas.")
            })?),
        };
        if let Some(scopes) = &scopes
            && let Some(scope_error) = validate_scopes(scopes)
        {
            return Err(format!("Target «{target_id}»: {scope_error}"));
        }
        propose_steps.push(DecompositionStepRequest { target_id, scopes });
    }

    Ok(DecompositionProposal {
        request_targets,
        propose_steps,
    })
}

fn validate_scopes(scopes: &[String]) -> Option<String> {
    if scopes.is_empty() {
        return Some("necesita al menos un scope.".into());
    }
    for raw in scopes {
        let path = raw.trim();
        if path.is_empty() {
            return Some("un scope está vacío.".into());
        }
        if path.starts_with('/')
            || path
                .split(['/', '\\'])
                .any(|segment| segment == "..")
        {
            return Some(format!("scope no válido: '{path}'."));
        }
    }
    None
}

fn unique_scopes(paths: &[String]) -> Vec<FeatureScope> {
    let mut scopes = Vec::with_capacity(paths.len());
    let mut taken: Vec<String> = Vec::new();
    for raw in paths {
        let trimmed = raw.trim();
        let path = if trimmed.is_empty() { "." } else { trimmed };
        let id = scope_id(path, &taken);
        taken.push(id.clone());
        scopes.push(FeatureScope {
            id,
            path: path.to_string(),
        });
    }
    scopes
}

fn next_target_id(name: &str, taken: &[String]) -> String {
    let slug = slugify(name);
    let base = format!("target-{}", if slug.is_empty() { "repo" } else { &slug });
    if !taken.iter().any(|id| id == &base) {
        return base;
    }
    let mut index = 2;
    loop {
        let candidate = format!("{base}-{index}");
        if !taken.iter().any(|id| id == &candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn add_target(feature: &Feature, targets: &[FeatureTarget], request: &DecompositionTargetRequest) -> FeatureTarget {
    let taken: Vec<String> = targets.iter().map(|target| target.id.clone()).collect();
    let slug = slugify(&request.name);
    let slug = if slug.is_empty() {
        "repo".to_string()
    } else {
        slug
    };
    let details = match request.relative_path.as_deref().filter(|path| !path.is_empty()) {
        Some(relative) => relative.to_string(),
        None => match &feature.root {
            Some(root) => join_path(&[&root.relative_path, SUBMODULES_DIR, &slug]),
            None => slug,
        },
    };
    FeatureTarget {
        id: next_target_id(&request.name, &taken),
        repo_id: request.repo_id.clone(),
        subprofile_id: None,
        name: request.name.clone(),
        repo_path: request.repo_path.clone(),
        base_branch: if request.base_branch.is_empty() {
            DEFAULT_BASE_BRANCH.to_string()
        } else {
            request.base_branch.clone()
        },
        branch: branch_name(&feature.kind, &feature.name),
        relative_path: details,
        scopes: unique_scopes(&request.scopes),
        bootstrap: Vec::new(),
        instructions: String::new(),
    }
}

fn with_scopes(target: &FeatureTarget, paths: &[String]) -> FeatureTarget {
    FeatureTarget {
        scopes: unique_scopes(paths),
        ..target.clone()
    }
}

fn merge_step(mut generated: FeatureStep, previous: Option<&FeatureStep>) -> FeatureStep {
    let Some(previous) = previous else {
        return generated;
    };
    generated.status = previous.status.clone();
    generated.session_id = previous.session_id.clone();
    generated.profile_id = previous.profile_id.clone();
    generated.agent_id = previous.agent_id.clone();
    generated.context_hash = previous.context_hash.clone();
    generated
}

/// Aplica una propuesta ya validada. Solo flujo estándar: en `fast` no hay
/// coordinador. Aprobar marca `coordinate` como hecho y refresca el grafo,
/// conservando el estado de los pasos que siguen existiendo.
pub fn apply_decomposition(
    feature: &Feature,
    proposal: &DecompositionProposal,
    now: u64,
) -> Result<DecompositionOutcome, String> {
    if feature.flow != "standard" {
        return Err("El flujo rápido no tiene coordinador ni descomposición.".into());
    }
    let Some(coordinate) = feature
        .steps
        .iter()
        .find(|step| step.step_type == "coordinate")
        .cloned()
    else {
        return Err("La feature no tiene paso de coordinación.".into());
    };

    let mut targets = feature.targets.clone();
    let mut added_target_ids = Vec::new();

    for request in &proposal.request_targets {
        if let Some(existing) = targets
            .iter()
            .find(|target| target.repo_path == request.repo_path)
            .cloned()
        {
            for target in targets.iter_mut() {
                if target.id == existing.id {
                    *target = with_scopes(target, &request.scopes);
                }
            }
            continue;
        }
        if feature
            .root
            .as_ref()
            .is_some_and(|root| root.repo_path == request.repo_path)
        {
            return Err(format!(
                "«{}» es el metarepo: no puede entrar también como target.",
                request.name
            ));
        }
        let target = add_target(feature, &targets, request);
        added_target_ids.push(target.id.clone());
        targets.push(target);
    }

    for request in &proposal.propose_steps {
        let Some(target) = targets
            .iter()
            .find(|item| item.id == request.target_id)
            .cloned()
        else {
            return Err(format!(
                "El target '{}' no existe en la feature.",
                request.target_id
            ));
        };
        if let Some(scopes) = &request.scopes {
            for item in targets.iter_mut() {
                if item.id == target.id {
                    *item = with_scopes(item, scopes);
                }
            }
        }
    }

    let mut updated = Feature {
        targets,
        updated_at: now,
        ..feature.clone()
    };
    let generated = expand_steps(&updated);
    let previous: std::collections::HashMap<String, FeatureStep> = feature
        .steps
        .iter()
        .map(|step| (step.id.clone(), step.clone()))
        .collect();
    let steps = generated
        .into_iter()
        .map(|step| {
            if step.step_type == "coordinate" {
                FeatureStep {
                    status: "done".into(),
                    session_id: coordinate.session_id.clone(),
                    profile_id: coordinate.profile_id.clone(),
                    agent_id: coordinate.agent_id.clone(),
                    context_hash: coordinate.context_hash.clone(),
                    ..step
                }
            } else {
                let key = step.id.clone();
                merge_step(step, previous.get(&key))
            }
        })
        .collect();

    updated.status = if feature.status == "blocked" {
        "blocked".into()
    } else {
        "running".into()
    };
    updated.steps = steps;
    Ok(DecompositionOutcome {
        feature: updated,
        added_target_ids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::features::model::FeatureRootInput;
    use crate::core::domain::features::model::FeatureTargetInput;
    use crate::core::domain::features::test_support::make_started_feature_with;
    use serde_json::json;

    fn feature() -> Feature {
        make_started_feature_with(
            |input| {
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
            },
            2,
        )
    }

    fn block(value: Value) -> String {
        format!("# Plan\n\n```feature-decomposition\n{value}\n```\n")
    }

    fn empty_proposal() -> DecompositionProposal {
        DecompositionProposal::default()
    }

    #[test]
    fn parse_requires_the_block() {
        let error = parse_decomposition("# Sin bloque").unwrap_err();
        assert!(error.contains("feature-decomposition"));
    }

    #[test]
    fn parse_reads_targets_and_scopes_and_rejects_broken_json() {
        let content = block(json!({
            "requestTargets": [{ "name": "Back", "repoPath": "/repos/back", "scopes": ["api"] }],
            "proposeSteps": [{ "targetId": "target-front", "scopes": ["src"] }]
        }));
        let proposal = parse_decomposition(&content).unwrap();
        let target = &proposal.request_targets[0];
        assert_eq!(target.name, "Back");
        assert_eq!(target.repo_path, "/repos/back");
        assert_eq!(target.base_branch, "main");
        assert_eq!(
            proposal.propose_steps[0],
            DecompositionStepRequest {
                target_id: "target-front".into(),
                scopes: Some(vec!["src".into()]),
            }
        );

        assert!(parse_decomposition("```feature-decomposition\n{no json}\n```").is_err());
    }

    #[test]
    fn parse_rejects_scopes_outside_the_folder() {
        let content = block(json!({
            "proposeSteps": [{ "targetId": "target-front", "scopes": ["../fuera"] }]
        }));
        let error = parse_decomposition(&content).unwrap_err();
        assert!(error.contains("no válido"));
    }

    #[test]
    fn parse_defaults_target_scopes_and_rejects_invalid_shapes() {
        let proposal = parse_decomposition(&block(json!({
            "requestTargets": [{ "name": " Back ", "repoPath": "/repos/back", "baseBranch": " " }]
        })))
        .unwrap();
        assert_eq!(proposal.request_targets[0].name, "Back");
        assert_eq!(proposal.request_targets[0].base_branch, "main");
        assert_eq!(proposal.request_targets[0].scopes, vec!["."]);

        let cases = [
            (json!("[]"), "objeto JSON"),
            (json!({ "requestTargets": "no" }), "requestTargets"),
            (json!({ "requestTargets": [1] }), "objeto"),
            (json!({ "requestTargets": [{ "name": "Back" }] }), "name"),
            (json!({ "requestTargets": [{ "name": "Back", "repoPath": "/r", "scopes": null }] }), "scopes"),
            (json!({ "requestTargets": [{ "name": "Back", "repoPath": "/r", "scopes": [] }] }), "al menos un scope"),
            (json!({ "requestTargets": [{ "name": "Back", "repoPath": "/r", "scopes": [" "] }] }), "vacío"),
            (json!({ "requestTargets": [{ "name": "Back", "repoPath": "/r", "scopes": ["/abs"] }] }), "no válido"),
            (json!({ "proposeSteps": "no" }), "proposeSteps"),
            (json!({ "proposeSteps": [1] }), "objeto"),
            (json!({ "proposeSteps": [{}] }), "targetId"),
            (json!({ "proposeSteps": [{ "targetId": "t", "scopes": ["a", 2] }] }), "scopes"),
        ];
        for (value, expected) in cases {
            let raw = block(value);
            let error = parse_decomposition(&raw).unwrap_err();
            assert!(
                error.contains(expected),
                "error '{error}' debería contener '{expected}'"
            );
        }
    }

    #[test]
    fn apply_marks_coordination_done_and_keeps_its_session() {
        let base = feature();
        let with_session = Feature {
            steps: base
                .steps
                .iter()
                .map(|step| {
                    if step.step_type == "coordinate" {
                        FeatureStep {
                            session_id: Some("ses-1".into()),
                            status: "running".into(),
                            ..step.clone()
                        }
                    } else {
                        step.clone()
                    }
                })
                .collect(),
            ..base
        };

        let result = apply_decomposition(&with_session, &empty_proposal(), 3).unwrap();
        let coordinate = result
            .feature
            .steps
            .iter()
            .find(|step| step.step_type == "coordinate")
            .unwrap();
        assert_eq!(coordinate.status, "done");
        assert_eq!(coordinate.session_id.as_deref(), Some("ses-1"));
        assert_eq!(result.feature.status, "running");
        assert!(result.added_target_ids.is_empty());
    }

    #[test]
    fn apply_adds_target_and_refreshes_its_steps() {
        let result = apply_decomposition(
            &feature(),
            &DecompositionProposal {
                request_targets: vec![DecompositionTargetRequest {
                    name: "Back".into(),
                    repo_id: Some("back".into()),
                    repo_path: "/repos/back".into(),
                    base_branch: "develop".into(),
                    relative_path: None,
                    scopes: vec!["api".into(), "db".into()],
                }],
                propose_steps: vec![DecompositionStepRequest {
                    target_id: "target-front".into(),
                    scopes: Some(vec!["web".into(), "shared".into()]),
                }],
            },
            3,
        )
        .unwrap();

        let back = result
            .feature
            .targets
            .iter()
            .find(|target| target.name == "Back")
            .unwrap();
        assert_eq!(result.added_target_ids, vec![back.id.clone()]);
        assert_eq!(back.relative_path, "main/repos/back");
        assert_eq!(back.base_branch, "develop");
        assert_eq!(
            back.scopes.iter().map(|s| s.path.as_str()).collect::<Vec<_>>(),
            vec!["api", "db"]
        );
        let front = result
            .feature
            .targets
            .iter()
            .find(|target| target.name == "Front")
            .unwrap();
        assert_eq!(
            front.scopes.iter().map(|s| s.path.as_str()).collect::<Vec<_>>(),
            vec!["web", "shared"]
        );
        let back_plans = result
            .feature
            .steps
            .iter()
            .filter(|step| {
                step.target_id.as_deref() == Some(back.id.as_str()) && step.step_type == "plan"
            })
            .count();
        assert_eq!(back_plans, 2);
        let recon = result
            .feature
            .steps
            .iter()
            .filter(|step| step.step_type == "recon")
            .count();
        assert_eq!(recon, 4);
    }

    #[test]
    fn apply_reuses_target_by_path_and_rejects_unknown_ids() {
        let reused = apply_decomposition(
            &feature(),
            &DecompositionProposal {
                request_targets: vec![DecompositionTargetRequest {
                    name: "Front otra vez".into(),
                    repo_id: Some("front".into()),
                    repo_path: "/repos/front".into(),
                    base_branch: "main".into(),
                    relative_path: None,
                    scopes: vec!["unico".into()],
                }],
                propose_steps: Vec::new(),
            },
            3,
        )
        .unwrap();
        assert!(reused.added_target_ids.is_empty());
        assert_eq!(
            reused.feature.targets[0]
                .scopes
                .iter()
                .map(|s| s.path.as_str())
                .collect::<Vec<_>>(),
            vec!["unico"]
        );

        let unknown = apply_decomposition(
            &feature(),
            &DecompositionProposal {
                request_targets: Vec::new(),
                propose_steps: vec![DecompositionStepRequest {
                    target_id: "nope".into(),
                    scopes: None,
                }],
            },
            3,
        )
        .unwrap_err();
        assert!(unknown.contains("no existe"));
    }

    #[test]
    fn apply_rejects_fast_flow_and_metarepo_as_target() {
        let fast = make_started_feature_with(|input| input.kind = "hotfix".into(), 2);
        let error = apply_decomposition(&fast, &empty_proposal(), 3).unwrap_err();
        assert!(error.contains("flujo rápido"));

        let error = apply_decomposition(
            &feature(),
            &DecompositionProposal {
                request_targets: vec![DecompositionTargetRequest {
                    name: "Main".into(),
                    repo_id: None,
                    repo_path: "/repos/main".into(),
                    base_branch: "main".into(),
                    relative_path: None,
                    scopes: vec![".".into()],
                }],
                propose_steps: Vec::new(),
            },
            3,
        )
        .unwrap_err();
        assert!(error.contains("metarepo"));
    }

    #[test]
    fn apply_dedupes_target_ids_and_preserves_following_step_state() {
        let base = feature();
        let result = apply_decomposition(
            &base,
            &DecompositionProposal {
                request_targets: vec![DecompositionTargetRequest {
                    name: "Front".into(),
                    repo_id: None,
                    repo_path: "/repos/other".into(),
                    base_branch: "main".into(),
                    relative_path: Some("custom".into()),
                    scopes: vec!["x".into(), "x".into()],
                }],
                propose_steps: Vec::new(),
            },
            10,
        )
        .unwrap();
        let added = result
            .feature
            .targets
            .iter()
            .find(|target| target.repo_path == "/repos/other")
            .unwrap();
        assert_eq!(added.id, "target-front-2");
        assert_eq!(added.relative_path, "custom");
        assert_eq!(added.scopes.len(), 2);
        assert_ne!(added.scopes[0].id, added.scopes[1].id);
        assert_eq!(result.feature.updated_at, 10);

        let mut running = feature();
        let front_recon = running
            .steps
            .iter()
            .find(|step| step.step_type == "recon")
            .unwrap()
            .id
            .clone();
        for step in &mut running.steps {
            if step.id == front_recon {
                step.status = "done".into();
                step.session_id = Some("ses-recon".into());
                step.profile_id = Some("recon-prof".into());
                step.agent_id = Some("explorer".into());
                step.context_hash = Some("hash-r".into());
            }
        }
        let preserved = apply_decomposition(
            &running,
            &DecompositionProposal {
                propose_steps: vec![DecompositionStepRequest {
                    target_id: "target-front".into(),
                    scopes: Some(vec!["front".into()]),
                }],
                ..Default::default()
            },
            11,
        )
        .unwrap();
        let recon = preserved
            .feature
            .steps
            .iter()
            .find(|step| step.id == front_recon)
            .unwrap();
        assert_eq!(recon.status, "done");
        assert_eq!(recon.session_id.as_deref(), Some("ses-recon"));
        assert_eq!(recon.profile_id.as_deref(), Some("recon-prof"));
        assert_eq!(recon.agent_id.as_deref(), Some("explorer"));
        assert_eq!(recon.context_hash.as_deref(), Some("hash-r"));
    }
}
