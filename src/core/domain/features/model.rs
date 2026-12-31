//! Modelo de una feature: tipos de entrada, invariantes y transiciones,
//! portado de `OpenConfApp/src/domain/features/model.ts`.
//!
//! Sin disco, sin git y sin persistencia: los tipos persistidos viven en
//! `crate::core::model` y aquí solo se construyen y validan.

use std::collections::HashSet;

use crate::core::domain::shared::paths::slugify;
use crate::core::model::{
    BootstrapEntry, Feature, FeatureRoot, FeatureScope, FeatureTarget, IssueRef,
};

pub const FEATURE_KINDS: [&str; 4] = ["feature", "fix", "hotfix", "chore"];
pub const STEP_TYPES: [&str; 6] = [
    "coordinate",
    "recon",
    "plan",
    "implement",
    "verify",
    "integrate",
];

pub const DEFAULT_BASE_BRANCH: &str = "main";
/// Carpeta del metarepo donde viven los submódulos, como en el flujo real.
pub const SUBMODULES_DIR: &str = "repos";

const BOOTSTRAP_MODES: [&str; 4] = ["auto", "copy", "link", "clone"];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeatureRootInput {
    pub repo_id: Option<String>,
    pub name: String,
    pub repo_path: String,
    pub base_branch: Option<String>,
    pub branch: Option<String>,
    pub relative_path: Option<String>,
    pub bootstrap: Vec<BootstrapEntry>,
    pub instructions: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeatureTargetInput {
    pub id: Option<String>,
    pub repo_id: Option<String>,
    pub subprofile_id: Option<String>,
    pub name: String,
    pub repo_path: String,
    pub base_branch: Option<String>,
    pub branch: Option<String>,
    pub relative_path: Option<String>,
    pub scopes: Vec<String>,
    pub bootstrap: Vec<BootstrapEntry>,
    pub instructions: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CreateFeatureInput {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub brief: Option<String>,
    pub instructions: Option<String>,
    pub global_instructions: Option<String>,
    pub issue: Option<IssueRef>,
    pub directory: String,
    pub root: Option<FeatureRootInput>,
    pub targets: Vec<FeatureTargetInput>,
    pub now: u64,
}

pub fn flow_for_kind(kind: &str) -> &'static str {
    if kind == "hotfix" || kind == "chore" {
        "fast"
    } else {
        "standard"
    }
}

pub fn branch_prefix(kind: &str) -> String {
    if kind == "feature" {
        "feature".to_string()
    } else {
        kind.to_string()
    }
}

/// `feature/checkout-stripe`, `hotfix/caida-pagos`…
pub fn branch_name(kind: &str, name: &str) -> String {
    let slug = slugify(name);
    let work = if slug.is_empty() {
        "trabajo".to_string()
    } else {
        slug
    };
    format!("{}/{}", branch_prefix(kind), work)
}

/// `scope-front`; dos rutas que colisionan se desempatan con sufijo.
pub fn scope_id(path: &str, taken: &[String]) -> String {
    let source = if path == "." { "root" } else { path };
    let slug = slugify(source);
    let base = format!("scope-{}", if slug.is_empty() { "root" } else { &slug });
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

pub fn join_path(parts: &[&str]) -> String {
    parts
        .iter()
        .copied()
        .filter(|part| !part.is_empty())
        .enumerate()
        .map(|(index, part)| {
            if index == 0 {
                part.trim_end_matches('/').to_string()
            } else {
                part.trim_matches('/').to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn root_directory(feature: &Feature) -> Option<String> {
    feature
        .root
        .as_ref()
        .map(|root| join_path(&[&feature.directory, &root.relative_path]))
}

pub fn target_directory(feature: &Feature, target: &FeatureTarget) -> String {
    join_path(&[&feature.directory, &target.relative_path])
}

fn normalize_bootstrap(
    raw: &[BootstrapEntry],
    label: &str,
) -> Result<Vec<BootstrapEntry>, String> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for item in raw {
        let path = item.path.trim();
        if path.is_empty() || path == "." {
            return Err(format!(
                "«{label}»: una entrada de bootstrap no tiene ruta."
            ));
        }
        let has_parent = path.split(['/', '\\']).any(|segment| segment == "..");
        if path.starts_with('/') || has_parent || path == ".git" || path.starts_with(".git/") {
            return Err(format!(
                "«{label}»: ruta de bootstrap no válida: '{path}'."
            ));
        }
        if !BOOTSTRAP_MODES.contains(&item.mode.as_str()) {
            return Err(format!(
                "«{label}»: modo de bootstrap desconocido: '{}'.",
                item.mode
            ));
        }
        if !seen.insert(path.to_string()) {
            return Err(format!("«{label}»: bootstrap repetido: '{path}'."));
        }
        entries.push(BootstrapEntry {
            path: path.to_string(),
            mode: item.mode.clone(),
            required: item.required,
        });
    }
    Ok(entries)
}

fn normalize_scopes(raw: &[String], taken: &mut Vec<String>) -> Vec<FeatureScope> {
    let fallback = [".".to_string()];
    let paths: &[String] = if raw.is_empty() { &fallback } else { raw };
    let mut scopes = Vec::with_capacity(paths.len());
    for path in paths {
        let trimmed = path.trim();
        let trimmed = if trimmed.is_empty() { "." } else { trimmed };
        let id = scope_id(trimmed, taken);
        taken.push(id.clone());
        scopes.push(FeatureScope {
            id,
            path: trimmed.to_string(),
        });
    }
    scopes
}

fn target_relative_path(input: &FeatureTargetInput, root: Option<&FeatureRoot>) -> String {
    if let Some(relative) = input.relative_path.as_deref().map(str::trim)
        && !relative.is_empty()
    {
        return relative.to_string();
    }
    let slug = slugify(&input.name);
    let own = if slug.is_empty() { "repo".to_string() } else { slug };
    match root {
        Some(root) => join_path(&[&root.relative_path, SUBMODULES_DIR, &own]),
        None => own,
    }
}

fn target_id(input: &FeatureTargetInput, taken: &[String]) -> String {
    if let Some(id) = input.id.as_deref().map(str::trim)
        && !id.is_empty()
    {
        return id.to_string();
    }
    let slug = slugify(&input.name);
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

fn trimmed_or_empty(value: Option<&String>) -> String {
    value.map(|text| text.trim().to_string()).unwrap_or_default()
}

fn trimmed_base_branch(value: Option<&String>) -> String {
    value
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
        .unwrap_or(DEFAULT_BASE_BRANCH)
        .to_string()
}

/// Crea el borrador. No toca disco ni valida el alcance: eso es `start_feature`.
pub fn create_feature_draft(input: CreateFeatureInput) -> Result<Feature, String> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("Ponle un nombre a la feature.".into());
    }
    if input.directory.trim().is_empty() {
        return Err("La feature necesita una carpeta.".into());
    }
    if !FEATURE_KINDS.contains(&input.kind.as_str()) {
        return Err(format!("Tipo de feature desconocido: '{}'.", input.kind));
    }
    if input.targets.is_empty() {
        return Err("Elige al menos un repositorio.".into());
    }

    let root_relative = input
        .root
        .as_ref()
        .map(|root| {
            root.relative_path
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| slugify(&root.name))
        });
    if input.root.is_some() && root_relative.as_deref().is_none_or(str::is_empty) {
        return Err("El metarepo necesita un nombre válido.".into());
    }
    let root = match &input.root {
        Some(root_input) => {
            let label = root_input.name.trim();
            let label = if label.is_empty() { "metarepo" } else { label };
            let bootstrap = normalize_bootstrap(&root_input.bootstrap, label)?;
            Some(FeatureRoot {
                repo_id: root_input.repo_id.clone(),
                name: root_input.name.trim().to_string(),
                repo_path: root_input.repo_path.trim().to_string(),
                base_branch: trimmed_base_branch(root_input.base_branch.as_ref()),
                branch: root_input
                    .branch
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| branch_name(&input.kind, &name)),
                relative_path: root_relative.unwrap_or_default(),
                bootstrap,
                instructions: trimmed_or_empty(root_input.instructions.as_ref()),
            })
        }
        None => None,
    };
    if let Some(root) = &root
        && (root.name.is_empty() || root.repo_path.is_empty())
    {
        return Err("El metarepo necesita nombre y ruta.".into());
    }

    let mut repo_paths = HashSet::new();
    if let Some(root) = &root {
        repo_paths.insert(root.repo_path.clone());
    }
    let mut target_ids: Vec<String> = Vec::new();
    let mut scope_ids: Vec<String> = Vec::new();
    let mut targets = Vec::with_capacity(input.targets.len());

    for raw in &input.targets {
        let target_name = raw.name.trim().to_string();
        let repo_path = raw.repo_path.trim().to_string();
        if target_name.is_empty() {
            return Err("Cada repositorio necesita un nombre.".into());
        }
        if repo_path.is_empty() {
            return Err(format!(
                "El repositorio «{target_name}» necesita una ruta."
            ));
        }
        if !repo_paths.insert(repo_path.clone()) {
            return Err(format!(
                "El repositorio «{target_name}» está repetido en la feature."
            ));
        }
        let bootstrap = normalize_bootstrap(&raw.bootstrap, &target_name)?;
        let id = target_id(raw, &target_ids);
        let mut normalized_input = raw.clone();
        normalized_input.name = target_name.clone();
        let relative_path = target_relative_path(&normalized_input, root.as_ref());
        let scopes = normalize_scopes(&raw.scopes, &mut scope_ids);
        let target = FeatureTarget {
            id: id.clone(),
            repo_id: raw.repo_id.clone(),
            subprofile_id: raw.subprofile_id.clone(),
            name: target_name,
            repo_path,
            base_branch: trimmed_base_branch(raw.base_branch.as_ref()),
            branch: raw
                .branch
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| branch_name(&input.kind, &name)),
            relative_path,
            scopes,
            bootstrap,
            instructions: trimmed_or_empty(raw.instructions.as_ref()),
        };
        target_ids.push(id);
        targets.push(target);
    }

    Ok(Feature {
        id: input.id,
        name,
        kind: input.kind.clone(),
        flow: flow_for_kind(&input.kind).to_string(),
        status: "draft".into(),
        brief: input
            .brief
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string(),
        instructions: trimmed_or_empty(input.instructions.as_ref()),
        global_instructions: trimmed_or_empty(input.global_instructions.as_ref()),
        issue: input.issue,
        directory: input.directory.trim().to_string(),
        root,
        targets,
        steps: Vec::new(),
        created_at: input.now,
        updated_at: input.now,
    })
}

/// Cierra el alcance: issue, brief y scopes. No crea worktrees ni pasos.
pub fn confirm_feature(feature: Feature, now: u64) -> Result<Feature, String> {
    if feature.status != "draft" {
        return Err("Solo se confirma una feature en borrador.".into());
    }
    if feature.brief.trim().is_empty() {
        return Err("Describe la feature antes de confirmarla.".into());
    }
    if feature.targets.is_empty() {
        return Err("La feature necesita al menos un repositorio.".into());
    }
    if feature.targets.iter().any(|target| target.scopes.is_empty()) {
        return Err("Cada repositorio necesita al menos un scope.".into());
    }
    Ok(Feature {
        status: "confirmed".into(),
        updated_at: now,
        ..feature
    })
}

pub fn can_transition_step(from: &str, to: &str) -> bool {
    let allowed: &[&str] = match from {
        "pending" => &["running", "done", "skipped", "failed"],
        "running" => &["awaiting-review", "done", "failed"],
        "awaiting-review" => &["running", "done", "failed"],
        "done" => &[],
        "failed" => &["running", "skipped"],
        "skipped" => &["pending"],
        _ => &[],
    };
    allowed.contains(&to)
}

/// Mueve un paso. `awaiting-review` es el gate (plan aprobado, verificación en
/// verde); el usuario lo cierra con `done`.
pub fn transition_step(
    feature: Feature,
    step_id: &str,
    to: &str,
    now: u64,
) -> Result<Feature, String> {
    let step = feature
        .steps
        .iter()
        .find(|item| item.id == step_id)
        .ok_or_else(|| format!("El paso '{step_id}' no existe."))?;
    if !can_transition_step(&step.status, to) {
        return Err(format!(
            "No se puede pasar de '{}' a '{to}'.",
            step.status
        ));
    }
    let status = if feature.status == "confirmed" {
        "running".to_string()
    } else {
        feature.status.clone()
    };
    let steps = feature
        .steps
        .into_iter()
        .map(|mut item| {
            if item.id == step_id {
                item.status = to.to_string();
            }
            item
        })
        .collect();
    Ok(Feature {
        status,
        steps,
        updated_at: now,
        ..feature
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureProgress {
    pub done: usize,
    pub total: usize,
}

pub fn feature_progress(feature: &Feature) -> FeatureProgress {
    let counted = feature
        .steps
        .iter()
        .filter(|step| step.status != "skipped")
        .collect::<Vec<_>>();
    FeatureProgress {
        done: counted.iter().filter(|step| step.status == "done").count(),
        total: counted.len(),
    }
}

pub fn is_feature_closed(feature: &Feature) -> bool {
    matches!(feature.status.as_str(), "done" | "failed" | "cancelled")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::features::test_support::{
        make_feature, make_feature_with, make_started_feature,
    };

    fn bootstrap(path: &str, mode: &str, required: bool) -> BootstrapEntry {
        BootstrapEntry {
            path: path.into(),
            mode: mode.into(),
            required,
        }
    }

    #[test]
    fn create_draft_defaults_branch_base_scope_and_timestamps() {
        let feature = make_feature();

        assert_eq!(feature.status, "draft");
        assert_eq!(feature.flow, "standard");
        assert!(feature.steps.is_empty());
        assert_eq!(feature.targets.len(), 1);
        assert_eq!(feature.created_at, 1000);
        assert_eq!(feature.updated_at, 1000);
        assert_eq!(feature.brief, "Añadir el checkout con Stripe");
        assert_eq!(feature.instructions, "");
        assert_eq!(feature.global_instructions, "");
        assert!(feature.root.is_none());
        let target = &feature.targets[0];
        assert_eq!(target.branch, "feature/checkout-con-stripe");
        assert_eq!(target.base_branch, "main");
        assert_eq!(target.relative_path, "web");
        assert_eq!(target.id, "target-web");
        assert_eq!(
            target.scopes,
            vec![FeatureScope {
                id: "scope-root".into(),
                path: ".".into()
            }]
        );
    }

    #[test]
    fn create_draft_rejects_empty_name_directory_targets_and_duplicates() {
        assert_eq!(
            create_feature_draft(CreateFeatureInput {
                name: "  ".into(),
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err(),
            "Ponle un nombre a la feature."
        );
        assert_eq!(
            create_feature_draft(CreateFeatureInput {
                directory: "  ".into(),
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err(),
            "La feature necesita una carpeta."
        );
        assert_eq!(
            create_feature_draft(CreateFeatureInput {
                targets: Vec::new(),
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err(),
            "Elige al menos un repositorio."
        );
        assert_eq!(
            create_feature_draft(CreateFeatureInput {
                targets: vec![
                    FeatureTargetInput {
                        name: "A".into(),
                        repo_path: "/a".into(),
                        ..Default::default()
                    },
                    FeatureTargetInput {
                        name: "B".into(),
                        repo_path: "/a".into(),
                        ..Default::default()
                    },
                ],
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err(),
            "El repositorio «B» está repetido en la feature."
        );
    }

    #[test]
    fn create_draft_rejects_unknown_kind_and_missing_target_fields() {
        assert_eq!(
            create_feature_draft(CreateFeatureInput {
                kind: "raro".into(),
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err(),
            "Tipo de feature desconocido: 'raro'."
        );
        assert_eq!(
            create_feature_draft(CreateFeatureInput {
                targets: vec![FeatureTargetInput {
                    name: " ".into(),
                    repo_path: "/a".into(),
                    ..Default::default()
                }],
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err(),
            "Cada repositorio necesita un nombre."
        );
        assert_eq!(
            create_feature_draft(CreateFeatureInput {
                targets: vec![FeatureTargetInput {
                    name: "A".into(),
                    repo_path: " ".into(),
                    ..Default::default()
                }],
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err(),
            "El repositorio «A» necesita una ruta."
        );
    }

    #[test]
    fn create_draft_root_invalid_and_missing_fields() {
        assert_eq!(
            create_feature_draft(CreateFeatureInput {
                root: Some(FeatureRootInput {
                    name: "!!!".into(),
                    repo_path: "/repos/main".into(),
                    ..Default::default()
                }),
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err(),
            "El metarepo necesita un nombre válido."
        );
        assert_eq!(
            create_feature_draft(CreateFeatureInput {
                root: Some(FeatureRootInput {
                    name: "Main".into(),
                    repo_path: " ".into(),
                    ..Default::default()
                }),
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err(),
            "El metarepo necesita nombre y ruta."
        );
    }

    #[test]
    fn multirepo_root_and_subrepo_paths() {
        let feature = make_feature_with(|input| {
            input.root = Some(FeatureRootInput {
                repo_id: Some("main".into()),
                name: "Main".into(),
                repo_path: "/repos/main".into(),
                ..Default::default()
            });
            input.targets = vec![
                FeatureTargetInput {
                    repo_id: Some("front".into()),
                    name: "Front".into(),
                    repo_path: "/repos/front".into(),
                    scopes: vec!["apps/web".into()],
                    ..Default::default()
                },
                FeatureTargetInput {
                    repo_id: Some("back".into()),
                    name: "Back".into(),
                    repo_path: "/repos/back".into(),
                    ..Default::default()
                },
            ];
        });

        let root = feature.root.as_ref().expect("raíz");
        assert_eq!(root.relative_path, "main");
        assert_eq!(root.branch, "feature/checkout-con-stripe");
        assert_eq!(feature.targets[0].relative_path, "main/repos/front");
        assert_eq!(feature.targets[1].relative_path, "main/repos/back");
        assert_eq!(
            root_directory(&feature).as_deref(),
            Some("/data/features/feat-1/main")
        );
        assert_eq!(
            target_directory(&feature, &feature.targets[0]),
            "/data/features/feat-1/main/repos/front"
        );
    }

    #[test]
    fn monorepo_is_one_target_with_several_scopes() {
        let feature = make_feature_with(|input| {
            input.targets = vec![FeatureTargetInput {
                repo_id: Some("b".into()),
                name: "B".into(),
                repo_path: "/repos/b".into(),
                scopes: vec!["front".into(), "back".into()],
                ..Default::default()
            }];
        });

        assert!(feature.root.is_none());
        let paths: Vec<&str> = feature.targets[0]
            .scopes
            .iter()
            .map(|scope| scope.path.as_str())
            .collect();
        assert_eq!(paths, vec!["front", "back"]);
        assert_eq!(
            target_directory(&feature, &feature.targets[0]),
            "/data/features/feat-1/b"
        );
    }

    #[test]
    fn duplicate_scope_ids_get_suffix() {
        assert_eq!(scope_id("front", &[]), "scope-front");
        assert_eq!(
            scope_id("front", &["scope-front".into()]),
            "scope-front-2"
        );
        assert_eq!(scope_id(".", &[]), "scope-root");

        let feature = make_feature_with(|input| {
            input.targets = vec![FeatureTargetInput {
                repo_id: None,
                name: "A".into(),
                repo_path: "/a".into(),
                scopes: vec!["front".into(), "front".into()],
                ..Default::default()
            }];
        });
        let ids: Vec<&str> = feature.targets[0]
            .scopes
            .iter()
            .map(|scope| scope.id.as_str())
            .collect();
        assert_eq!(ids, vec!["scope-front", "scope-front-2"]);
    }

    #[test]
    fn duplicate_target_names_get_suffix_and_explicit_fields_win() {
        let feature = make_feature_with(|input| {
            input.targets = vec![
                FeatureTargetInput {
                    name: "Web".into(),
                    repo_path: "/a".into(),
                    ..Default::default()
                },
                FeatureTargetInput {
                    name: "Web".into(),
                    repo_path: "/b".into(),
                    base_branch: Some(" dev ".into()),
                    branch: Some(" feat/x ".into()),
                    relative_path: Some(" custom ".into()),
                    instructions: Some("  capa  ".into()),
                    ..Default::default()
                },
            ];
        });
        assert_eq!(feature.targets[0].id, "target-web");
        assert_eq!(feature.targets[1].id, "target-web-2");
        let second = &feature.targets[1];
        assert_eq!(second.base_branch, "dev");
        assert_eq!(second.branch, "feat/x");
        assert_eq!(second.relative_path, "custom");
        assert_eq!(second.instructions, "capa");
    }

    #[test]
    fn bootstrap_normalizes_target_and_root_entries() {
        let feature = make_feature_with(|input| {
            input.root = Some(FeatureRootInput {
                repo_id: Some("main".into()),
                name: "Main".into(),
                repo_path: "/repos/main".into(),
                bootstrap: vec![BootstrapEntry {
                    path: ".env.local".into(),
                    mode: "clone".into(),
                    required: false,
                }],
                ..Default::default()
            });
            input.targets = vec![FeatureTargetInput {
                repo_id: Some("front".into()),
                name: "Front".into(),
                repo_path: "/repos/front".into(),
                bootstrap: vec![
                    bootstrap(".env", "copy", false),
                    bootstrap("node_modules", "auto", true),
                ],
                ..Default::default()
            }];
        });
        assert_eq!(
            feature.root.as_ref().unwrap().bootstrap,
            vec![bootstrap(".env.local", "clone", false)]
        );
        assert_eq!(
            feature.targets[0].bootstrap,
            vec![
                bootstrap(".env", "copy", false),
                bootstrap("node_modules", "auto", true)
            ]
        );
    }

    #[test]
    fn bootstrap_rejects_unsafe_unknown_duplicate_and_empty_paths() {
        let with_bootstrap = |bootstrap: Vec<BootstrapEntry>| {
            create_feature_draft(CreateFeatureInput {
                targets: vec![FeatureTargetInput {
                    repo_id: None,
                    name: "Web".into(),
                    repo_path: "/web".into(),
                    bootstrap,
                    ..Default::default()
                }],
                ..super::super::test_support::make_feature_input()
            })
            .unwrap_err()
        };

        assert_eq!(
            with_bootstrap(vec![bootstrap("../fuera", "copy", false)]),
            "«Web»: ruta de bootstrap no válida: '../fuera'."
        );
        assert_eq!(
            with_bootstrap(vec![bootstrap(".git/config", "copy", false)]),
            "«Web»: ruta de bootstrap no válida: '.git/config'."
        );
        assert_eq!(
            with_bootstrap(vec![bootstrap(".env", "symlink", false)]),
            "«Web»: modo de bootstrap desconocido: 'symlink'."
        );
        assert_eq!(
            with_bootstrap(vec![
                bootstrap(".env", "copy", false),
                bootstrap(".env", "link", false),
            ]),
            "«Web»: bootstrap repetido: '.env'."
        );
        assert_eq!(
            with_bootstrap(vec![bootstrap("  ", "copy", false)]),
            "«Web»: una entrada de bootstrap no tiene ruta."
        );
        assert_eq!(
            with_bootstrap(vec![bootstrap(".", "copy", false)]),
            "«Web»: una entrada de bootstrap no tiene ruta."
        );
    }

    #[test]
    fn flows_and_branch_names_follow_kind() {
        assert_eq!(flow_for_kind("feature"), "standard");
        assert_eq!(flow_for_kind("fix"), "standard");
        assert_eq!(flow_for_kind("hotfix"), "fast");
        assert_eq!(flow_for_kind("chore"), "fast");

        assert_eq!(branch_prefix("feature"), "feature");
        assert_eq!(branch_prefix("fix"), "fix");
        assert_eq!(branch_name("hotfix", "Caída de pagos"), "hotfix/caida-de-pagos");
        assert_eq!(branch_name("chore", "Actualizar CI"), "chore/actualizar-ci");
        assert_eq!(branch_name("feature", "!!!"), "feature/trabajo");
    }

    #[test]
    fn join_path_filters_empty_and_slashes() {
        assert_eq!(join_path(&["/a/", "/b/", "", "c"]), "/a/b/c");
        assert_eq!(join_path(&["", ""]), "");
        assert_eq!(join_path(&["root", "repos", "web"]), "root/repos/web");
    }

    #[test]
    fn confirm_requires_draft_brief_and_scopes() {
        assert_eq!(
            confirm_feature(
                make_feature_with(|input| input.brief = Some("  ".into())),
                2
            )
            .unwrap_err(),
            "Describe la feature antes de confirmarla."
        );
        let mut no_targets = make_feature();
        no_targets.targets.clear();
        assert_eq!(
            confirm_feature(no_targets, 2).unwrap_err(),
            "La feature necesita al menos un repositorio."
        );
        let mut no_scopes = make_feature();
        no_scopes.targets[0].scopes.clear();
        assert_eq!(
            confirm_feature(no_scopes, 2).unwrap_err(),
            "Cada repositorio necesita al menos un scope."
        );

        let confirmed = confirm_feature(make_feature(), 1500).unwrap();
        assert_eq!(confirmed.status, "confirmed");
        assert_eq!(confirmed.updated_at, 1500);
        assert_eq!(
            confirm_feature(confirmed, 2).unwrap_err(),
            "Solo se confirma una feature en borrador."
        );
    }

    #[test]
    fn transitions_allow_and_reject_states() {
        assert!(!can_transition_step("pending", "awaiting-review"));
        assert!(!can_transition_step("done", "running"));
        assert!(can_transition_step("running", "awaiting-review"));
        assert!(can_transition_step("pending", "skipped"));
        assert!(can_transition_step("failed", "skipped"));
        assert!(can_transition_step("skipped", "pending"));
        assert!(!can_transition_step("raro", "done"));

        let feature = make_started_feature();
        let coordinate = feature
            .steps
            .iter()
            .find(|step| step.step_type == "coordinate")
            .unwrap()
            .id
            .clone();
        assert_eq!(
            transition_step(feature.clone(), "no-existe", "done", 3).unwrap_err(),
            "El paso 'no-existe' no existe."
        );
        let done = transition_step(feature.clone(), &coordinate, "done", 3000).unwrap();
        assert_eq!(done.status, "running");
        assert_eq!(done.updated_at, 3000);
        assert_eq!(
            transition_step(done, &coordinate, "running", 3).unwrap_err(),
            "No se puede pasar de 'done' a 'running'."
        );
    }

    #[test]
    fn progress_ignores_skipped_and_closed_states() {
        let feature = make_started_feature();
        let coordinate = feature
            .steps
            .iter()
            .find(|step| step.step_type == "coordinate")
            .unwrap()
            .id
            .clone();
        let skipped = transition_step(feature, &coordinate, "skipped", 3000).unwrap();
        assert_eq!(
            feature_progress(&skipped),
            FeatureProgress { done: 0, total: 5 }
        );

        let mut closed = make_feature();
        assert!(!is_feature_closed(&closed));
        for status in ["done", "failed", "cancelled"] {
            closed.status = status.into();
            assert!(is_feature_closed(&closed));
        }
        closed.status = "running".into();
        assert!(!is_feature_closed(&closed));
    }
}
