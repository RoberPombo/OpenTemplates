//! Features desde la UI: listado, alta/edición, artefactos, provisión,
//! instrucciones del runner, pasos y borrado con preview.
//!
//! La lógica de modelo (borradores, flujo, pasos, borrado) se reutiliza desde
//! `core::domain::features`; aquí solo se adaptan los formularios de Slint y se
//! llaman los comandos de `core::commands::features`.

use crate::core::commands::common::now_ms;
use crate::core::commands::features as cmd;
use crate::core::domain::features::usecases::{self, AdvanceStepAction, FeatureStore};
use crate::core::domain::features::{
    CreateFeatureInput, FeatureRootInput, FeatureTargetInput, branch_status_label,
    can_confirm_deletion, create_feature_draft, deletion_error, deletion_notice, feature_progress,
    needs_dirty_confirmation, step_label,
};
use crate::core::domain::shared::paths::slugify;
use crate::core::feature_runner as cmd_runner;
use crate::core::model::{
    Feature, FeatureArtifact, FeatureDeleteEntry, FeatureDeletePreview, FeatureProvisionOutcome,
    FeatureTarget,
};
use crate::core::state::AppState;
use crate::core::store;
use crate::{FeatureArtifactItem, FeatureDeleteEntryItem, FeatureItem, FeatureStepItem};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeatureForm {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub brief: String,
    pub instructions: String,
    pub root_name: String,
    pub root_path: String,
    pub targets: String,
}

impl FeatureForm {
    pub fn from_feature(feature: &Feature, instructions: &str) -> Self {
        let (root_name, root_path) = feature
            .root
            .as_ref()
            .map(|root| (root.name.clone(), root.repo_path.clone()))
            .unwrap_or_default();
        Self {
            id: feature.id.clone(),
            name: feature.name.clone(),
            kind: feature.kind.clone(),
            brief: feature.brief.clone(),
            instructions: instructions.to_string(),
            root_name,
            root_path,
            targets: format_targets(feature),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FeatureDetail {
    pub feature: Feature,
    pub instructions: String,
    pub artifacts: Vec<FeatureArtifact>,
}

#[derive(Debug, Clone)]
pub struct FeatureSnapshot {
    pub features: Vec<Feature>,
    pub detail: Option<FeatureDetail>,
}

#[derive(Debug, Clone)]
pub struct FeatureSaved {
    pub snapshot: FeatureSnapshot,
    pub feature: Feature,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct FeatureProvisionResult {
    pub snapshot: FeatureSnapshot,
    pub summary: String,
    pub blocked: bool,
}

#[derive(Debug, Clone)]
pub struct FeatureDeleteView {
    pub preview: FeatureDeletePreview,
    pub entries: Vec<FeatureDeleteEntryItem>,
    pub warning: String,
    pub dirty_required: bool,
    pub can_confirm: bool,
}

#[derive(Debug, Clone)]
pub struct FeatureDeleteResult {
    pub snapshot: FeatureSnapshot,
    pub message: String,
    pub deleted: bool,
}

struct ParsedTarget {
    name: String,
    path: String,
    scopes: Vec<String>,
}

struct CmdFeatureStore<'a> {
    state: &'a AppState,
}

impl FeatureStore for CmdFeatureStore<'_> {
    fn save(&mut self, feature: Feature) -> Result<Feature, String> {
        cmd::save_feature(self.state, feature)
    }
}

fn format_targets(feature: &Feature) -> String {
    feature
        .targets
        .iter()
        .map(|target| {
            let scopes = target
                .scopes
                .iter()
                .map(|scope| scope.path.as_str())
                .filter(|path| !path.trim().is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            let scopes = if scopes.is_empty() {
                ".".to_string()
            } else {
                scopes
            };
            format!("{} | {} | {}", target.name, target.repo_path, scopes)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_targets(text: &str) -> Result<Vec<ParsedTarget>, String> {
    let mut targets = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        if parts.len() < 2 || parts.len() > 3 {
            return Err(format!(
                "Línea {} de targets no válida: usa «nombre | ruta | scopes».",
                index + 1
            ));
        }
        let name = parts[0];
        let path = parts[1];
        if name.is_empty() || path.is_empty() {
            return Err(format!(
                "La línea {} de targets necesita nombre y ruta.",
                index + 1
            ));
        }
        let scopes = parts
            .get(2)
            .map(|raw| {
                raw.split(',')
                    .map(str::trim)
                    .filter(|scope| !scope.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        targets.push(ParsedTarget {
            name: name.to_string(),
            path: path.to_string(),
            scopes,
        });
    }
    Ok(targets)
}

fn target_input(parsed: &ParsedTarget, existing: Option<&FeatureTarget>) -> FeatureTargetInput {
    match existing {
        Some(target) => FeatureTargetInput {
            id: Some(target.id.clone()),
            repo_id: target.repo_id.clone(),
            subprofile_id: target.subprofile_id.clone(),
            name: parsed.name.clone(),
            repo_path: parsed.path.clone(),
            base_branch: Some(target.base_branch.clone()),
            branch: Some(target.branch.clone()),
            relative_path: Some(target.relative_path.clone()),
            scopes: parsed.scopes.clone(),
            bootstrap: target.bootstrap.clone(),
            instructions: Some(target.instructions.clone()),
        },
        None => FeatureTargetInput {
            name: parsed.name.clone(),
            repo_path: parsed.path.clone(),
            scopes: parsed.scopes.clone(),
            ..FeatureTargetInput::default()
        },
    }
}

fn root_input(
    form: &FeatureForm,
    existing: Option<&Feature>,
) -> Result<Option<FeatureRootInput>, String> {
    let name = form.root_name.trim();
    let path = form.root_path.trim();
    if name.is_empty() && path.is_empty() {
        return Ok(None);
    }
    if name.is_empty() || path.is_empty() {
        return Err("El metarepo necesita nombre y ruta.".into());
    }
    Ok(Some(match existing.and_then(|feature| feature.root.as_ref()) {
        Some(root) => FeatureRootInput {
            repo_id: root.repo_id.clone(),
            name: name.to_string(),
            repo_path: path.to_string(),
            base_branch: Some(root.base_branch.clone()),
            branch: Some(root.branch.clone()),
            relative_path: Some(root.relative_path.clone()),
            bootstrap: root.bootstrap.clone(),
            instructions: Some(root.instructions.clone()),
        },
        None => FeatureRootInput {
            name: name.to_string(),
            repo_path: path.to_string(),
            ..FeatureRootInput::default()
        },
    }))
}

fn new_feature_id(state: &AppState, name: &str) -> String {
    let slug = slugify(name);
    let base = if slug.is_empty() {
        "feature".to_string()
    } else {
        store::sanitize_id(&slug)
    };
    let existing: Vec<String> = cmd::list_features(state)
        .into_iter()
        .map(|feature| feature.id)
        .collect();
    if !existing.iter().any(|id| id == &base) {
        return base;
    }
    let mut index = 2;
    loop {
        let candidate = format!("{base}-{index}");
        if !existing.iter().any(|id| id == &candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn feature_from_form(
    state: &AppState,
    form: &FeatureForm,
    existing: Option<&Feature>,
    now: u64,
) -> Result<Feature, String> {
    let id = match existing {
        Some(feature) => feature.id.clone(),
        None => {
            let requested = form.id.trim();
            if !requested.is_empty() {
                return Err(format!("La feature '{requested}' no existe"));
            }
            new_feature_id(state, &form.name)
        }
    };
    let directory = match existing {
        Some(feature) => feature.directory.clone(),
        None => state
            .data_dir
            .join("features")
            .join(&id)
            .to_string_lossy()
            .to_string(),
    };
    let parsed_targets = parse_targets(&form.targets)?;
    let mut used = vec![false; existing.map(|feature| feature.targets.len()).unwrap_or(0)];
    let mut targets = Vec::with_capacity(parsed_targets.len());
    for parsed in &parsed_targets {
        let mut matched = None;
        if let Some(feature) = existing {
            for (index, target) in feature.targets.iter().enumerate() {
                if !used[index]
                    && (target.repo_path == parsed.path || target.name == parsed.name)
                {
                    matched = Some(index);
                    break;
                }
            }
        }
        if let Some(index) = matched {
            used[index] = true;
            let target = existing.map(|feature| &feature.targets[index]);
            targets.push(target_input(parsed, target));
        } else {
            targets.push(target_input(parsed, None));
        }
    }
    let kind = if form.kind.trim().is_empty() {
        "feature"
    } else {
        form.kind.trim()
    };
    let input = CreateFeatureInput {
        id,
        name: form.name.clone(),
        kind: kind.to_string(),
        brief: Some(form.brief.clone()),
        instructions: Some(form.instructions.clone()),
        global_instructions: existing.map(|feature| feature.global_instructions.clone()),
        issue: existing.and_then(|feature| feature.issue.clone()),
        directory,
        root: root_input(form, existing)?,
        targets,
        now,
    };
    let mut feature = create_feature_draft(input)?;
    if let Some(existing) = existing {
        feature.flow = existing.flow.clone();
        feature.status = existing.status.clone();
        feature.steps = existing.steps.clone();
        feature.created_at = existing.created_at;
        feature.updated_at = now;
    }
    Ok(feature)
}

/// Lista features y carga el detalle de la seleccionada (o la primera).
pub fn refresh(state: &AppState, selected_id: Option<&str>) -> Result<FeatureSnapshot, String> {
    let features = cmd::list_features(state);
    let chosen = selected_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .filter(|id| features.iter().any(|feature| feature.id == *id))
        .map(str::to_string)
        .or_else(|| features.first().map(|feature| feature.id.clone()));
    let detail = match chosen {
        Some(id) => Some(load_detail(state, &id)?),
        None => None,
    };
    Ok(FeatureSnapshot { features, detail })
}

pub fn load_detail(state: &AppState, id: &str) -> Result<FeatureDetail, String> {
    let feature = cmd::feature_of(state, id)?;
    let instructions = cmd_runner::feature_instructions(state, id.to_string())?;
    let artifacts = cmd::feature_artifacts(state, id.to_string())?;
    Ok(FeatureDetail {
        feature,
        instructions,
        artifacts,
    })
}

pub fn save_feature_form(state: &AppState, form: &FeatureForm) -> Result<FeatureSaved, String> {
    let requested = form.id.trim().to_string();
    let existing = if requested.is_empty() {
        None
    } else {
        Some(cmd::feature_of(state, &requested)?)
    };
    let feature = feature_from_form(state, form, existing.as_ref(), now_ms())?;
    let saved = cmd::save_feature(state, feature)?;
    let saved = cmd_runner::save_feature_instructions(
        state,
        saved.id.clone(),
        saved.instructions.clone(),
    )?;
    let snapshot = refresh(state, Some(&saved.id))?;
    Ok(FeatureSaved {
        snapshot,
        feature: saved,
        summary: "Feature guardada.".into(),
    })
}

pub fn save_instructions(
    state: &AppState,
    id: &str,
    content: String,
) -> Result<FeatureSaved, String> {
    let feature = cmd_runner::save_feature_instructions(state, id.to_string(), content)?;
    let snapshot = refresh(state, Some(&feature.id))?;
    Ok(FeatureSaved {
        snapshot,
        feature,
        summary: "Instrucciones del runner guardadas.".into(),
    })
}

pub fn write_artifact(
    state: &AppState,
    id: &str,
    name: &str,
    content: &str,
) -> Result<FeatureSaved, String> {
    let artifact =
        cmd::write_feature_artifact(state, id.to_string(), name.to_string(), content.to_string())?;
    let feature = cmd::feature_of(state, id)?;
    let snapshot = refresh(state, Some(id))?;
    Ok(FeatureSaved {
        snapshot,
        feature,
        summary: format!("Artefacto '{}' guardado.", artifact.name),
    })
}

pub fn confirm_and_start(state: &AppState, id: &str) -> Result<FeatureSaved, String> {
    let feature = cmd::feature_of(state, id)?;
    let saved = usecases::start_feature(&mut CmdFeatureStore { state }, feature, now_ms())?;
    let snapshot = refresh(state, Some(&saved.id))?;
    Ok(FeatureSaved {
        snapshot,
        feature: saved,
        summary: "Feature confirmada; pasos expandidos.".into(),
    })
}

pub fn advance_step(
    state: &AppState,
    id: &str,
    step_id: &str,
    action: &str,
) -> Result<FeatureSaved, String> {
    let feature = cmd::feature_of(state, id)?;
    let action = match action.trim() {
        "finish" => AdvanceStepAction::Finish,
        "approve" => AdvanceStepAction::Approve,
        other => return Err(format!("Acción de paso no válida: '{other}'")),
    };
    let saved = usecases::advance_step(
        &mut CmdFeatureStore { state },
        feature,
        step_id,
        action,
        now_ms(),
    )?;
    let snapshot = refresh(state, Some(&saved.id))?;
    Ok(FeatureSaved {
        snapshot,
        feature: saved,
        summary: "Paso actualizado.".into(),
    })
}

fn provision_summary(outcome: &FeatureProvisionOutcome) -> String {
    let mut lines = vec![if outcome.blocked {
        format!(
            "Feature «{}» bloqueada: {} error(es).",
            outcome.feature.name,
            outcome.errors.len()
        )
    } else {
        format!(
            "Feature «{}» provisionada: {} worktree(s).",
            outcome.feature.name,
            outcome.worktrees.len()
        )
    }];
    for worktree in &outcome.worktrees {
        lines.push(format!(
            "{} · {} → {}",
            worktree.role, worktree.branch, worktree.path
        ));
    }
    if !outcome.applied.is_empty() {
        lines.push(format!("Bootstrap aplicado: {}", outcome.applied.join(", ")));
    }
    for warning in &outcome.warnings {
        lines.push(format!("Aviso: {warning}"));
    }
    for error in &outcome.errors {
        lines.push(format!("Error: {error}"));
    }
    lines.join("\n")
}

pub fn provision(state: &AppState, id: &str) -> Result<FeatureProvisionResult, String> {
    let outcome = cmd::provision_feature(state, id.to_string())?;
    let snapshot = refresh(state, Some(&outcome.feature.id))?;
    let summary = provision_summary(&outcome);
    Ok(FeatureProvisionResult {
        snapshot,
        summary,
        blocked: outcome.blocked,
    })
}

fn delete_entry_item(entry: &FeatureDeleteEntry) -> FeatureDeleteEntryItem {
    let role = if entry.role == "root" {
        "metarepo"
    } else {
        "target"
    };
    let branch_status = branch_status_label(entry);
    let state = if !entry.exists {
        "carpeta no encontrada"
    } else if entry.dirty {
        "cambios sin commitear"
    } else {
        "limpio"
    };
    FeatureDeleteEntryItem {
        title: format!("{} · {} · {}", entry.name, role, state).into(),
        detail: format!(
            "{}\nrama {} · {}",
            entry.path, entry.branch, branch_status
        )
        .into(),
        branch_status: branch_status.into(),
        dirty: entry.dirty,
        exists: entry.exists,
    }
}

pub fn delete_preview(state: &AppState, id: &str) -> Result<FeatureDeleteView, String> {
    let preview = cmd::feature_delete_preview(state, id.to_string())?;
    let entries = preview.worktrees.iter().map(delete_entry_item).collect();
    let dirty_required = needs_dirty_confirmation(&preview);
    let mut warnings = Vec::new();
    if dirty_required {
        warnings.push(
            "Hay worktrees con cambios sin commitear: activa «Forzar borrado» para continuar."
                .to_string(),
        );
    }
    warnings.extend(preview.warnings.iter().cloned());
    let can_confirm = can_confirm_deletion(&preview, false);
    Ok(FeatureDeleteView {
        preview,
        entries,
        warning: warnings.join("\n"),
        dirty_required,
        can_confirm,
    })
}

pub async fn delete_feature(
    state: &AppState,
    id: &str,
    force_dirty: bool,
) -> Result<FeatureDeleteResult, String> {
    let preview = cmd::feature_delete_preview(state, id.to_string())?;
    if !can_confirm_deletion(&preview, force_dirty) {
        return Err(
            "Hay worktrees con cambios sin commitear: activa «Forzar borrado» para eliminarlos."
                .into(),
        );
    }
    let outcome = cmd::delete_feature(state, id.to_string(), force_dirty).await?;
    let message = if outcome.feature_deleted {
        deletion_notice(&outcome)
    } else {
        deletion_error(&outcome)
    };
    let snapshot = refresh(
        state,
        if outcome.feature_deleted {
            None
        } else {
            Some(id)
        },
    )?;
    Ok(FeatureDeleteResult {
        snapshot,
        message,
        deleted: outcome.feature_deleted,
    })
}

pub fn feature_item(feature: &Feature) -> FeatureItem {
    let progress = feature_progress(feature);
    let mut segments = vec![
        feature.kind.clone(),
        feature.flow.clone(),
        feature.status.clone(),
    ];
    if !feature.steps.is_empty() {
        segments.push(format!("{}/{} pasos", progress.done, progress.total));
    }
    let repos = feature.targets.len() + usize::from(feature.root.is_some());
    segments.push(format!("{repos} repo(s)"));
    let progress_text = if feature.steps.is_empty() {
        "—".to_string()
    } else {
        format!("{}/{}", progress.done, progress.total)
    };
    FeatureItem {
        id: feature.id.as_str().into(),
        name: feature.name.as_str().into(),
        detail: segments.join(" · ").into(),
        status: feature.status.as_str().into(),
        progress: progress_text.into(),
    }
}

pub fn feature_items(features: &[Feature]) -> Vec<FeatureItem> {
    features.iter().map(feature_item).collect()
}

pub fn step_items(feature: &Feature) -> Vec<FeatureStepItem> {
    feature
        .steps
        .iter()
        .map(|step| {
            let detail = if step.depends_on.is_empty() {
                "sin dependencias".to_string()
            } else {
                format!("depende de {}", step.depends_on.join(", "))
            };
            FeatureStepItem {
                id: step.id.as_str().into(),
                label: step_label(feature, step).into(),
                status: step.status.as_str().into(),
                detail: detail.into(),
                can_finish: step.status == "running",
                can_approve: step.status == "awaiting-review",
            }
        })
        .collect()
}

pub fn artifact_item(artifact: &FeatureArtifact) -> FeatureArtifactItem {
    FeatureArtifactItem {
        name: artifact.name.as_str().into(),
        detail: format!(
            "{} línea(s) · {} bytes",
            artifact.content.lines().count(),
            artifact.content.len()
        )
        .into(),
        content: artifact.content.as_str().into(),
    }
}

pub fn artifact_items(artifacts: &[FeatureArtifact]) -> Vec<FeatureArtifactItem> {
    artifacts.iter().map(artifact_item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::features::model::transition_step;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-features-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn form(name: &str) -> FeatureForm {
        FeatureForm {
            name: name.into(),
            kind: "feature".into(),
            brief: "Objetivo de prueba".into(),
            instructions: "Instrucciones iniciales".into(),
            root_name: "Meta".into(),
            root_path: "/tmp/repo-meta".into(),
            targets: "web | /tmp/repo-web | .\napi | /tmp/repo-api | src, tests".into(),
            ..FeatureForm::default()
        }
    }

    fn write_file(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn init_repo(path: &Path) {
        fs::create_dir_all(path).unwrap();
        write_file(&path.join(".gitignore"), "repos/\n");
        write_file(&path.join("README.md"), "demo\n");
        for args in [
            vec!["init", "-q", "-b", "main"],
            vec!["add", "."],
            vec![
                "-c",
                "user.email=test@example.com",
                "-c",
                "user.name=Test",
                "commit",
                "-qm",
                "init",
            ],
        ] {
            let status = std::process::Command::new("git")
                .arg("-C")
                .arg(path)
                .args(&args)
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?}");
        }
    }

    #[test]
    fn alta_listado_pasos_y_progreso_mapeados_a_items() {
        let root = temp_root("alta");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());

        let saved = save_feature_form(&state, &form("Checkout Stripe")).unwrap();
        let feature = &saved.feature;
        assert_eq!(feature.id, "checkout-stripe");
        assert_eq!(feature.status, "draft");
        assert_eq!(feature.kind, "feature");
        assert_eq!(feature.flow, "standard");
        assert_eq!(
            feature.directory,
            data_dir.join("features/checkout-stripe").to_string_lossy()
        );
        assert_eq!(feature.root.as_ref().unwrap().name, "Meta");
        assert_eq!(feature.targets.len(), 2);
        assert_eq!(feature.targets[0].name, "web");
        assert_eq!(feature.targets[1].scopes.len(), 2);
        assert_eq!(feature.targets[1].scopes[0].path, "src");
        assert_eq!(
            saved.snapshot.features.len(),
            1,
            "el snapshot debe listar la feature"
        );

        let item = feature_item(feature);
        assert_eq!(item.id.as_str(), "checkout-stripe");
        assert_eq!(item.name.as_str(), "Checkout Stripe");
        assert_eq!(item.status.as_str(), "draft");
        assert_eq!(item.progress.as_str(), "—");
        assert!(item.detail.as_str().contains("3 repo(s)"));
        assert!(feature_items(&saved.snapshot.features).len() == 1);

        let started = confirm_and_start(&state, "checkout-stripe").unwrap();
        assert_eq!(started.feature.status, "confirmed");
        assert_eq!(started.feature.steps.len(), 14);
        let steps = step_items(&started.feature);
        assert_eq!(steps.len(), 14);
        assert_eq!(steps[0].label.as_str(), "Coordinación");
        assert_eq!(steps[0].status.as_str(), "pending");
        assert!(!steps[0].can_finish);
        assert!(!steps[0].can_approve);
        let item = feature_item(&started.feature);
        assert_eq!(item.status.as_str(), "confirmed");
        assert_eq!(item.progress.as_str(), "0/14");
        assert!(item.detail.as_str().contains("0/14 pasos"));

        // Transición de un paso: se reutiliza el caso de uso del dominio.
        let step_id = started
            .feature
            .steps
            .iter()
            .find(|step| step.step_type == "implement")
            .unwrap()
            .id
            .clone();
        let moved = transition_step(started.feature.clone(), &step_id, "running", 10).unwrap();
        cmd::save_feature(&state, moved).unwrap();
        let finished = advance_step(&state, "checkout-stripe", &step_id, "finish").unwrap();
        let step = finished
            .feature
            .steps
            .iter()
            .find(|step| step.id == step_id)
            .unwrap();
        assert_eq!(step.status, "awaiting-review");
        let item = step_items(&finished.feature)
            .into_iter()
            .find(|item| item.id.as_str() == step_id.as_str())
            .unwrap();
        assert!(item.can_approve);
        assert!(!item.can_finish);

        let approved = advance_step(&state, "checkout-stripe", &step_id, "approve").unwrap();
        let step = approved
            .feature
            .steps
            .iter()
            .find(|step| step.id == step_id)
            .unwrap();
        assert_eq!(step.status, "done");

        assert!(save_feature_form(&state, &form("Checkout Stripe")).unwrap().feature.id == "checkout-stripe-2");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn edita_conserva_metadatos_y_artefactos_e_instrucciones() {
        let root = temp_root("edicion");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());

        let saved = save_feature_form(&state, &form("Checkout Stripe")).unwrap();
        let original_target_id = saved.feature.targets[0].id.clone();

        // Edición: cambia nombre, brief, root y targets; conserva id y metadatos.
        let edited = FeatureForm {
            id: "checkout-stripe".into(),
            name: "Checkout Stripe v2".into(),
            brief: "Nuevo brief".into(),
            instructions: "  Instrucciones editadas  ".into(),
            root_name: "Meta2".into(),
            root_path: "/tmp/repo-meta2".into(),
            targets: "web | /tmp/repo-web | src, docs\nnew | /tmp/repo-new | .".into(),
            ..FeatureForm::default()
        };
        let saved = save_feature_form(&state, &edited).unwrap();
        assert_eq!(saved.feature.id, "checkout-stripe");
        assert_eq!(saved.feature.name, "Checkout Stripe v2");
        assert_eq!(saved.feature.brief, "Nuevo brief");
        assert_eq!(saved.feature.instructions, "Instrucciones editadas");
        assert_eq!(saved.feature.root.as_ref().unwrap().name, "Meta2");
        assert_eq!(saved.feature.targets.len(), 2);
        assert_eq!(saved.feature.targets[0].id, original_target_id);
        assert_eq!(saved.feature.targets[0].branch, "feature/checkout-stripe");
        assert_eq!(saved.feature.targets[0].scopes.len(), 2);
        assert_eq!(saved.feature.targets[1].name, "new");
        assert_eq!(saved.feature.targets[1].branch, "feature/checkout-stripe-v2");

        let form_again = FeatureForm::from_feature(&saved.feature, &saved.snapshot.detail.as_ref().unwrap().instructions);
        assert_eq!(form_again.id, "checkout-stripe");
        assert!(form_again.targets.contains("web | /tmp/repo-web | src, docs"));

        let loaded = cmd_runner::feature_instructions(&state, "checkout-stripe".into()).unwrap();
        assert_eq!(loaded, "Instrucciones editadas");

        let instructions = save_instructions(&state, "checkout-stripe", "  Otras instrucciones  ".into()).unwrap();
        assert_eq!(instructions.feature.instructions, "Otras instrucciones");
        assert_eq!(
            cmd_runner::feature_instructions(&state, "checkout-stripe".into()).unwrap(),
            "Otras instrucciones"
        );

        let written = write_artifact(&state, "checkout-stripe", "NOTES.md", "notas\nmás").unwrap();
        let artifacts = written.snapshot.detail.as_ref().unwrap().artifacts.clone();
        assert!(artifacts.iter().any(|artifact| artifact.name == "NOTES.md" && artifact.content == "notas\nmás"));
        let artifact_items = artifact_items(&artifacts);
        assert_eq!(artifact_items[0].name.as_str(), "NOTES.md");
        assert!(artifact_items[0].detail.as_str().contains("2 línea(s)"));
        assert_eq!(
            cmd::feature_artifacts(&state, "checkout-stripe".into()).unwrap()[0].content,
            "notas\nmás"
        );
        assert!(write_artifact(&state, "checkout-stripe", "fuera.md", "x").is_err());

        drop(state);
        let reloaded = AppState::load(data_dir);
        let loaded = load_detail(&reloaded, "checkout-stripe").unwrap();
        assert_eq!(loaded.instructions, "Otras instrucciones");
        assert_eq!(loaded.artifacts.len(), 1);
        assert_eq!(
            cmd::list_features(&reloaded).iter().map(|feature| feature.name.clone()).collect::<Vec<_>>(),
            vec!["Checkout Stripe v2"]
        );

        drop(reloaded);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn valida_formulario_provisiona_y_borra_con_preview() {
        let root = temp_root("borrado");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());

        let invalid = [
            FeatureForm {
                name: "   ".into(),
                ..form("x")
            },
            FeatureForm {
                targets: String::new(),
                ..form("Sin targets")
            },
            FeatureForm {
                targets: "solo-nombre".into(),
                ..form("Target malo")
            },
            FeatureForm {
                root_name: String::new(),
                ..form("Root sin nombre")
            },
        ];
        for item in invalid {
            assert!(save_feature_form(&state, &item).is_err());
        }
        assert!(cmd::list_features(&state).is_empty());
        assert!(save_feature_form(
            &state,
            &FeatureForm {
                id: "no-existe".into(),
                ..form("Fantasma")
            }
        )
        .unwrap_err()
        .contains("no existe"));

        let repo = root.join("repo");
        let target_repo = root.join("repo-api");
        init_repo(&repo);
        init_repo(&target_repo);
        let saved = save_feature_form(
            &state,
            &FeatureForm {
                name: "Borrar demo".into(),
                kind: "fix".into(),
                brief: "brief".into(),
                instructions: String::new(),
                root_name: "Meta".into(),
                root_path: repo.to_string_lossy().to_string(),
                targets: format!("api | {} | .", target_repo.to_string_lossy()),
                id: String::new(),
            },
        )
        .unwrap();
        assert_eq!(saved.feature.id, "borrar-demo");
        assert_eq!(saved.feature.kind, "fix");
        assert_eq!(saved.feature.flow, "standard");

        // Sin confirmar, provisionar falla con el mensaje del dominio.
        let err = provision(&state, "borrar-demo").unwrap_err();
        assert!(err.contains("Confirma"), "{err}");

        // Confirmar y provisionar crea los worktrees de raíz y target.
        confirm_and_start(&state, "borrar-demo").unwrap();
        let provisioned = provision(&state, "borrar-demo").unwrap();
        assert!(!provisioned.blocked, "{}", provisioned.summary);
        assert!(provisioned.summary.contains("provisionada"));
        assert!(provisioned.snapshot.detail.is_some());
        let root_worktree = PathBuf::from(&saved.feature.directory).join("meta");
        assert!(root_worktree.is_dir());

        let preview = delete_preview(&state, "borrar-demo").unwrap();
        assert_eq!(preview.entries.len(), 2);
        assert!(!preview.can_confirm || !preview.dirty_required);
        let entry = &preview.entries[0];
        assert!(entry.title.as_str().contains("metarepo"));
        assert!(entry.detail.as_str().contains("rama"));

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let result = runtime
            .block_on(delete_feature(&state, "borrar-demo", false))
            .unwrap();
        assert!(result.deleted, "{}", result.message);
        assert!(result.message.contains("Feature eliminada"));
        assert!(cmd::list_features(&state).is_empty());
        assert!(result.snapshot.detail.is_none());
        assert!(!data_dir.join("features/borrar-demo").exists());

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn borrado_sucio_exige_confirmacion_y_los_errores_conservan_la_feature() {
        let root = temp_root("sucio");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());
        let repo = root.join("repo");
        init_repo(&repo);
        let created = save_feature_form(
            &state,
            &FeatureForm {
                name: "Sucia".into(),
                brief: "brief".into(),
                root_name: "Meta".into(),
                root_path: repo.to_string_lossy().to_string(),
                targets: String::new(),
                ..FeatureForm::default()
            },
        );
        // El modelo exige targets; usamos uno cuyo repo no exista para provocar error de provisión.
        assert!(created.is_err());
        let saved = save_feature_form(
            &state,
            &FeatureForm {
                targets: format!("api | {} | .", repo.to_string_lossy()),
                root_name: "Meta".into(),
                root_path: repo.to_string_lossy().to_string(),
                ..form("Sucia")
            },
        );
        assert!(saved.is_err(), "root y target no pueden repetir la misma ruta");
        let saved = save_feature_form(
            &state,
            &FeatureForm {
                root_name: String::new(),
                root_path: String::new(),
                targets: format!("api | {} | .", repo.to_string_lossy()),
                ..form("Sucia")
            },
        )
        .unwrap();
        assert_eq!(saved.feature.id, "sucia");
        confirm_and_start(&state, "sucia").unwrap();
        let provisioned = provision(&state, "sucia").unwrap();
        assert!(!provisioned.blocked, "{}", provisioned.summary);

        let worktree = PathBuf::from(&saved.feature.directory).join(
            &saved.feature.targets[0].relative_path,
        );
        write_file(&worktree.join("pendiente.txt"), "sin commitear\n");

        let preview = delete_preview(&state, "sucia").unwrap();
        assert!(preview.dirty_required);
        assert!(!preview.can_confirm);
        assert!(preview.warning.contains("Forzar"));
        assert!(preview.entries[0].dirty);

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let denied = runtime.block_on(delete_feature(&state, "sucia", false));
        assert!(denied.is_err());
        assert_eq!(cmd::list_features(&state).len(), 1);

        let forced = runtime
            .block_on(delete_feature(&state, "sucia", true))
            .unwrap();
        assert!(forced.deleted, "{}", forced.message);
        assert!(cmd::list_features(&state).is_empty());

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
