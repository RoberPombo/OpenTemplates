//! Casos de uso de features, portados de `OpenConfApp/src/domain/usecases`:
//! `CreateWorkspace`, `StartFeature`, `RepairWorkspace` y `DeleteFeature`.
//!
//! Adaptación a Rust: los gateways TS (clases con métodos async) aquí son
//! traits síncronos que solo declaran los métodos que usan estos casos de uso;
//! el adaptador real son los comandos de `core::commands`, y las pruebas usan
//! dobles en memoria. Las funciones son libres y reciben el gateway por
//! `&mut`, sin estado propio.

use crate::core::domain::features::model::STEP_TYPES;
use crate::core::domain::features::{coordinator, decomposition, flow, steps as feature_steps};
use crate::core::domain::workspace::workspace_name_error;
use crate::core::model::{
    ConfigOutcome, CreateWorkspaceInput, Feature, FeatureArtifact, FeatureDeleteOutcome,
    FeatureDeletePreview, FeatureProvisionOutcome, FeatureRunnerInfo, ModelPolicy, ProfileManifest,
    ServerInfo, Workspace, WorkspaceMode,
};

/// Métodos del gateway de workspaces que usan estos casos de uso.
pub trait WorkspaceGateway {
    fn create(&mut self, input: CreateWorkspaceInput) -> Result<ConfigOutcome, String>;
    fn repair(&mut self, id: &str) -> Result<ConfigOutcome, String>;
}

/// Métodos de persistencia de features que usa `StartFeature`.
pub trait FeatureStore {
    fn save(&mut self, feature: Feature) -> Result<Feature, String>;
}

/// Métodos de borrado de features que usa `DeleteFeature`.
pub trait FeatureDeleter {
    fn delete_preview(&mut self, id: &str) -> Result<FeatureDeletePreview, String>;
    fn delete(&mut self, id: &str, force_dirty: bool) -> Result<FeatureDeleteOutcome, String>;
}

/// Opciones de confirmación equivalentes a `ConfirmOptions` de TS.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfirmOptions {
    pub title: Option<String>,
    pub confirm_label: Option<String>,
    pub cancel_label: Option<String>,
    /// `default` o `danger`.
    pub tone: Option<String>,
}

/// Puerto de diálogo de confirmación (`ConfirmDialog` de TS).
pub trait ConfirmDialog {
    fn confirm(&mut self, message: &str, options: &ConfirmOptions) -> Result<bool, String>;
}

/// Crear un workspace: valida el nombre y delega en el gateway.
pub fn create_workspace<G: WorkspaceGateway>(
    gateway: &mut G,
    input: CreateWorkspaceInput,
) -> Result<ConfigOutcome, String> {
    if let Some(error) = workspace_name_error(&input.name) {
        return Err(error);
    }
    gateway.create(input)
}

/// Arrancar una feature: valida el alcance, expande el flujo y guarda.
pub fn start_feature<G: FeatureStore>(
    gateway: &mut G,
    feature: Feature,
    now: u64,
) -> Result<Feature, String> {
    let started = flow::start_feature(feature, now)?;
    gateway.save(started)
}

#[derive(Debug)]
pub enum RepairWorkspaceResult {
    NotRepaired,
    Repaired { outcome: Box<ConfigOutcome> },
}

fn repair_options() -> ConfirmOptions {
    ConfirmOptions {
        title: Some("Reparar workspace".into()),
        confirm_label: Some("Reparar".into()),
        ..ConfirmOptions::default()
    }
}

/// Reparación de un workspace `worktree` en estado `missing`. Solo `worktree`,
/// con confirmación explícita y sin borrar nada; la reparación real la hace el
/// gateway.
pub fn repair_workspace<G: WorkspaceGateway, C: ConfirmDialog>(
    gateway: &mut G,
    confirm: &mut C,
    workspace: &Workspace,
) -> Result<RepairWorkspaceResult, String> {
    if workspace.mode != WorkspaceMode::Worktree {
        return Err(
            "Solo se reparan workspaces worktree; los adhoc y principal no se tocan.".into(),
        );
    }
    let path = workspace
        .worktree_path
        .as_deref()
        .unwrap_or(&workspace.project_path);
    let branch = workspace.branch.as_deref().unwrap_or("(rama guardada)");
    let message = format!(
        "¿Reparar el workspace «{}»?\n\
         Se recreará el worktree en «{path}» sobre la rama «{branch}».\n\
         Si la rama ya no existe, se recrea desde la base guardada o la rama principal del repo.\n\
         No se borra nada; si la ruta existe y tiene contenido, la reparación fallará sin tocarla.",
        workspace.name
    );
    if !confirm.confirm(&message, &repair_options())? {
        return Ok(RepairWorkspaceResult::NotRepaired);
    }
    let outcome = gateway.repair(&workspace.id)?;
    Ok(RepairWorkspaceResult::Repaired {
        outcome: Box::new(outcome),
    })
}

/// Borrado completo de una feature: preview para confirmar y limpieza real.
pub fn delete_feature_preview<G: FeatureDeleter>(
    gateway: &mut G,
    id: &str,
) -> Result<FeatureDeletePreview, String> {
    gateway.delete_preview(id)
}

pub fn delete_feature<G: FeatureDeleter>(
    gateway: &mut G,
    id: &str,
    force_dirty: bool,
) -> Result<FeatureDeleteOutcome, String> {
    gateway.delete(id, force_dirty)
}

/// Métodos de arranque del contexto/servidor de un paso.
pub trait FeatureStepRunner {
    fn start_step_runner(
        &mut self,
        feature_id: &str,
        step_id: &str,
        profile_id: &str,
    ) -> Result<FeatureRunnerInfo, String>;
}

/// Métodos de arranque del contexto/servidor del coordinador.
pub trait FeatureRunner {
    fn start_runner(
        &mut self,
        feature_id: &str,
        profile_id: Option<&str>,
    ) -> Result<FeatureRunnerInfo, String>;
}

/// Escritura de artefactos compartidos de una feature.
pub trait FeatureArtifacts {
    fn write_artifact(
        &mut self,
        feature_id: &str,
        name: &str,
        content: &str,
    ) -> Result<FeatureArtifact, String>;
}

/// Provisión de worktrees de los targets de una feature.
pub trait FeatureProvisioner {
    fn provision(&mut self, feature_id: &str) -> Result<FeatureProvisionOutcome, String>;
}

/// Listado de perfiles que necesitan los casos de lanzamiento.
pub trait ProfileGateway {
    fn list(&mut self) -> Result<Vec<ProfileManifest>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRef {
    pub provider_id: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionCreateInput {
    pub directory: String,
    pub title: String,
    pub agent: Option<String>,
    pub model: Option<ModelRef>,
}

/// Sesiones del servidor opencode (`ChatServer` de TS).
pub trait ChatGateway {
    fn create_session(
        &mut self,
        server: &ServerInfo,
        input: &SessionCreateInput,
    ) -> Result<String, String>;
    fn prompt_session(
        &mut self,
        server: &ServerInfo,
        session_id: &str,
        text: &str,
    ) -> Result<(), String>;
    fn remove_session(&mut self, server: &ServerInfo, session_id: &str) -> Result<(), String>;
}

fn parse_model_ref(raw: &str) -> Option<ModelRef> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    let slash = value.find('/')?;
    if slash == 0 || slash == value.len() - 1 {
        return None;
    }
    Some(ModelRef {
        provider_id: value[..slash].to_string(),
        id: value[slash + 1..].to_string(),
    })
}

fn clean_model(raw: &str) -> Option<String> {
    let value = raw.trim();
    if parse_model_ref(value).is_some() {
        Some(value.to_string())
    } else {
        None
    }
}

fn clean_agent_id(raw: &str) -> Option<String> {
    let id = raw.trim();
    if id.is_empty()
        || id == "."
        || id == ".."
        || id.contains('/')
        || id.contains('\\')
        || id.contains("..")
        || id.chars().any(char::is_whitespace)
    {
        return None;
    }
    Some(id.to_string())
}

fn normalize_model_policy(raw: Option<&ModelPolicy>) -> Option<ModelPolicy> {
    let raw = raw?;
    let mut agents = std::collections::BTreeMap::new();
    for (raw_id, raw_model) in &raw.agents {
        if let (Some(id), Some(model)) = (clean_agent_id(raw_id), clean_model(raw_model)) {
            agents.insert(id, model);
        }
    }
    let mut steps = std::collections::BTreeMap::new();
    for (raw_step, raw_model) in &raw.steps {
        let step = raw_step.trim();
        if STEP_TYPES.contains(&step)
            && let Some(model) = clean_model(raw_model)
        {
            steps.insert(step.to_string(), model);
        }
    }
    let escalation = raw.escalation.as_deref().and_then(clean_model);
    if agents.is_empty() && steps.is_empty() && escalation.is_none() {
        return None;
    }
    Some(ModelPolicy {
        agents,
        steps,
        escalation,
    })
}

fn resolve_step_model(
    policy: Option<&ModelPolicy>,
    step_type: &str,
    agent_id: Option<&str>,
    fallback: Option<&str>,
) -> Option<String> {
    let policy = normalize_model_policy(policy);
    if STEP_TYPES.contains(&step_type)
        && let Some(model) = policy.as_ref().and_then(|policy| policy.steps.get(step_type))
    {
        return Some(model.clone());
    }
    let agent_id = agent_id.map(str::trim).filter(|id| !id.is_empty());
    if let Some(agent_id) = agent_id
        && let Some(model) = policy
            .as_ref()
            .and_then(|policy| policy.agents.get(agent_id))
    {
        return Some(model.clone());
    }
    fallback.map(|fallback| clean_model(fallback).unwrap_or_else(|| fallback.trim().to_string()))
}

#[derive(Debug, Clone)]
pub struct StepLaunch {
    pub feature: Feature,
    pub runner: FeatureRunnerInfo,
    pub step_id: String,
    pub session_id: String,
}

pub struct LaunchStepInput<'a> {
    pub feature: Feature,
    pub step_id: &'a str,
    pub profile_id: Option<&'a str>,
    pub default_profile_id: Option<&'a str>,
    pub now: u64,
}

/// Lanzar o reabrir la sesión de un paso. La app crea la sesión, la guarda en
/// el paso antes de enviar el encargo y reutiliza `session_id` al reabrir,
/// nunca la duplica.
pub fn launch_step<F, P, C>(
    features: &mut F,
    profiles: &mut P,
    chat: &mut C,
    input: LaunchStepInput<'_>,
) -> Result<StepLaunch, String>
where
    F: FeatureStore + FeatureStepRunner,
    P: ProfileGateway,
    C: ChatGateway,
{
    let LaunchStepInput {
        feature,
        step_id,
        profile_id,
        default_profile_id,
        now,
    } = input;
    let step = feature_steps::can_launch_step(&feature, step_id)?.clone();
    let profile_list = profiles.list()?;
    let profile_refs: Vec<feature_steps::StepProfileRef> = profile_list
        .iter()
        .map(|profile| feature_steps::StepProfileRef {
            id: profile.id.clone(),
            name: profile.name.clone(),
        })
        .collect();
    let resolved_profile =
        feature_steps::resolve_step_profile(&step, &profile_refs, default_profile_id, profile_id)
            .ok_or_else(|| "Crea un perfil antes de lanzar la sesión del paso.".to_string())?;
    let manifest = profile_list
        .iter()
        .find(|profile| profile.id == resolved_profile);
    let agent_id = feature_steps::resolve_step_agent(&step, manifest);

    let mut runner = features.start_step_runner(&feature.id, &step.id, &resolved_profile)?;
    if let Some(session_id) = step
        .session_id
        .as_deref()
        .filter(|session| !session.is_empty())
    {
        if let Some(hash) = step
            .context_hash
            .as_deref()
            .filter(|hash| !hash.is_empty())
            && hash != runner.context_hash
        {
            runner.warnings.push(
                "El contexto del paso cambió; la sesión guardada puede no estar en este servidor."
                    .into(),
            );
        }
        return Ok(StepLaunch {
            feature,
            runner,
            step_id: step.id,
            session_id: session_id.to_string(),
        });
    }

    let chosen_model = resolve_step_model(
        manifest.and_then(|profile| profile.model_policy.as_ref()),
        &step.step_type,
        agent_id.as_deref(),
        runner.server.model.as_deref(),
    );
    let input = SessionCreateInput {
        directory: runner.directory.clone(),
        title: feature_steps::step_session_title(&feature, &step),
        agent: agent_id.clone(),
        model: chosen_model.as_deref().and_then(parse_model_ref),
    };
    let session_id = chat.create_session(&runner.server, &input)?;
    let prompt = feature_steps::step_prompt(
        &feature,
        &step,
        &feature_steps::StepLaunchContext {
            profile: manifest,
            agent_id: agent_id.as_deref(),
            model: chosen_model.as_deref(),
            directory: &runner.directory,
        },
    )
    .ok_or_else(|| "Este paso se abre desde el panel del coordinador.".to_string())?;

    let steps = feature
        .steps
        .iter()
        .map(|item| {
            if item.id == step.id {
                crate::core::model::FeatureStep {
                    session_id: Some(session_id.clone()),
                    profile_id: Some(resolved_profile.clone()),
                    agent_id: agent_id.clone(),
                    context_hash: Some(runner.context_hash.clone()),
                    status: if item.status == "pending" {
                        "running".into()
                    } else {
                        item.status.clone()
                    },
                    ..item.clone()
                }
            } else {
                item.clone()
            }
        })
        .collect();
    let status = if feature.status == "confirmed" {
        "running".to_string()
    } else {
        feature.status.clone()
    };
    let updated = Feature {
        status,
        steps,
        updated_at: now,
        ..feature
    };

    let saved = match features.save(updated) {
        Ok(saved) => saved,
        Err(error) => {
            let _ = chat.remove_session(&runner.server, &session_id);
            return Err(error);
        }
    };

    // El encargo va después de guardar: si falla el envío, la sesión queda
    // recuperable desde el paso.
    chat.prompt_session(&runner.server, &session_id, &prompt)?;
    Ok(StepLaunch {
        feature: saved,
        runner,
        step_id: step.id,
        session_id,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvanceStepAction {
    Finish,
    Approve,
}

/// Avanzar un paso del grafo: terminar la sesión (`awaiting-review`) o
/// aprobar el gate (`done`). No lanza pasos siguientes.
pub fn advance_step<F: FeatureStore>(
    features: &mut F,
    feature: Feature,
    step_id: &str,
    action: AdvanceStepAction,
    now: u64,
) -> Result<Feature, String> {
    let to = match action {
        AdvanceStepAction::Finish => "awaiting-review",
        AdvanceStepAction::Approve => "done",
    };
    let result = feature_steps::advance_step(feature, step_id, to, now)?;
    features.save(result)
}

#[derive(Debug, Clone)]
pub struct DecompositionApproval {
    pub feature: Feature,
    pub added_targets: usize,
    pub warnings: Vec<String>,
}

/// Aprobar la descomposición del coordinador: valida el bloque propuesto,
/// refresca el grafo de pasos y provisiona los worktrees de los targets nuevos.
pub fn approve_decomposition<F>(
    features: &mut F,
    feature: Feature,
    content: &str,
    now: u64,
) -> Result<DecompositionApproval, String>
where
    F: FeatureStore + FeatureArtifacts + FeatureProvisioner,
{
    let parsed = decomposition::parse_decomposition(content)?;
    let applied = decomposition::apply_decomposition(&feature, &parsed, now)?;
    let added_targets = applied.added_target_ids.len();

    // El documento aprobado queda como artefacto compartido, no solo en el hilo.
    features.write_artifact(&feature.id, coordinator::DECOMPOSITION_FILE, content)?;
    let mut saved = features.save(applied.feature)?;
    let mut warnings = Vec::new();
    if added_targets > 0 {
        let outcome = features.provision(&saved.id)?;
        saved = outcome.feature;
        warnings.extend(outcome.errors);
        warnings.extend(outcome.warnings);
    }
    Ok(DecompositionApproval {
        feature: saved,
        added_targets,
        warnings,
    })
}

#[derive(Debug, Clone)]
pub struct CoordinatorLaunch {
    pub feature: Feature,
    pub runner: FeatureRunnerInfo,
    pub session_id: String,
}

/// Lanzar el coordinador de una feature estándar: arranca su contexto/servidor,
/// crea la sesión y le envía el encargo.
pub fn launch_coordinator<F, P, C>(
    features: &mut F,
    profiles: &mut P,
    chat: &mut C,
    feature: Feature,
    profile_id: Option<&str>,
    now: u64,
) -> Result<CoordinatorLaunch, String>
where
    F: FeatureStore + FeatureRunner,
    P: ProfileGateway,
    C: ChatGateway,
{
    let prompt = coordinator::coordinator_prompt(&feature)
        .ok_or_else(|| "El flujo rápido no tiene coordinador.".to_string())?;
    let coordinate = feature
        .steps
        .iter()
        .find(|step| step.step_type == "coordinate")
        .cloned()
        .ok_or_else(|| "La feature no tiene paso de coordinación.".to_string())?;

    let runner = features.start_runner(
        &feature.id,
        coordinate.profile_id.as_deref().or(profile_id),
    )?;
    if let Some(session_id) = coordinate
        .session_id
        .as_deref()
        .filter(|session| !session.is_empty())
    {
        return Ok(CoordinatorLaunch {
            feature,
            runner,
            session_id: session_id.to_string(),
        });
    }

    let all_profiles = profiles.list()?;
    let resolved_profile_id = runner
        .profile_id
        .clone()
        .or_else(|| coordinate.profile_id.clone())
        .or_else(|| profile_id.map(str::to_string));
    let manifest = resolved_profile_id
        .as_deref()
        .and_then(|id| all_profiles.iter().find(|profile| profile.id == id));
    let agent_id = feature_steps::resolve_step_agent(&coordinate, manifest);
    let chosen_model = resolve_step_model(
        manifest.and_then(|profile| profile.model_policy.as_ref()),
        &coordinate.step_type,
        agent_id.as_deref(),
        runner.server.model.as_deref(),
    );
    let input = SessionCreateInput {
        directory: runner.directory.clone(),
        title: format!("Coordinación · {}", feature.name),
        agent: agent_id.clone(),
        model: chosen_model.as_deref().and_then(parse_model_ref),
    };
    let session_id = chat.create_session(&runner.server, &input)?;

    let steps = feature
        .steps
        .iter()
        .map(|step| {
            if step.id == coordinate.id {
                crate::core::model::FeatureStep {
                    session_id: Some(session_id.clone()),
                    profile_id: runner.profile_id.clone().or_else(|| step.profile_id.clone()),
                    agent_id: agent_id.clone(),
                    status: if step.status == "pending" {
                        "running".into()
                    } else {
                        step.status.clone()
                    },
                    ..step.clone()
                }
            } else {
                step.clone()
            }
        })
        .collect();
    let status = if feature.status == "confirmed" {
        "running".to_string()
    } else {
        feature.status.clone()
    };
    let updated = Feature {
        status,
        steps,
        updated_at: now,
        ..feature
    };
    let saved = features.save(updated)?;
    // El encargo va al hilo después de guardar la sesión: si falla el envío, la
    // sesión queda recuperable desde la UI.
    chat.prompt_session(&runner.server, &session_id, &prompt)?;
    Ok(CoordinatorLaunch {
        feature: saved,
        runner,
        session_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::features::test_support::{
        make_feature, make_profile, make_started_feature, make_started_feature_with,
    };
    use crate::core::model::{FeatureDeleteSkip, FeatureStep};
    use std::collections::BTreeMap;

    fn outcome(workspace: Workspace) -> ConfigOutcome {
        ConfigOutcome {
            workspace,
            config_path: "/cfg".into(),
            agents_path: "/agents".into(),
            warnings: Vec::new(),
        }
    }

    fn make_workspace() -> Workspace {
        Workspace {
            id: "w1".into(),
            name: "Feature".into(),
            mode: WorkspaceMode::Worktree,
            repo_id: Some("r1".into()),
            project_path: "/wt/feature".into(),
            worktree_path: Some("/wt/feature".into()),
            branch: Some("feature".into()),
            missing: true,
            ..Workspace::default()
        }
    }

    struct FakeWorkspaceGateway {
        create_calls: Vec<CreateWorkspaceInput>,
        repair_calls: Vec<String>,
        workspace: Workspace,
        create_error: Option<String>,
        repair_error: Option<String>,
    }

    impl FakeWorkspaceGateway {
        fn new(workspace: Workspace) -> Self {
            Self {
                create_calls: Vec::new(),
                repair_calls: Vec::new(),
                workspace,
                create_error: None,
                repair_error: None,
            }
        }
    }

    impl WorkspaceGateway for FakeWorkspaceGateway {
        fn create(&mut self, input: CreateWorkspaceInput) -> Result<ConfigOutcome, String> {
            self.create_calls.push(input);
            if let Some(error) = &self.create_error {
                return Err(error.clone());
            }
            Ok(outcome(self.workspace.clone()))
        }

        fn repair(&mut self, id: &str) -> Result<ConfigOutcome, String> {
            self.repair_calls.push(id.to_string());
            if let Some(error) = &self.repair_error {
                return Err(error.clone());
            }
            Ok(outcome(self.workspace.clone()))
        }
    }

    struct FakeConfirm {
        answer: bool,
        error: Option<String>,
        messages: Vec<String>,
        options: Vec<ConfirmOptions>,
    }

    impl FakeConfirm {
        fn new(answer: bool) -> Self {
            Self {
                answer,
                error: None,
                messages: Vec::new(),
                options: Vec::new(),
            }
        }
    }

    impl ConfirmDialog for FakeConfirm {
        fn confirm(&mut self, message: &str, options: &ConfirmOptions) -> Result<bool, String> {
            self.messages.push(message.to_string());
            self.options.push(options.clone());
            if let Some(error) = &self.error {
                return Err(error.clone());
            }
            Ok(self.answer)
        }
    }

    fn sample_preview() -> FeatureDeletePreview {
        FeatureDeletePreview {
            feature_id: "feat-1".into(),
            name: "Demo".into(),
            directory: "/data/features/feat-1".into(),
            worktrees: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn sample_outcome() -> FeatureDeleteOutcome {
        FeatureDeleteOutcome {
            feature_deleted: true,
            removed_worktrees: vec!["/data/features/feat-1/meta".into()],
            removed_branches: vec!["feature/demo".into()],
            kept_branches: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }

    struct FakeFeatures {
        saved: Vec<Feature>,
        save_error: Option<String>,
        delete_calls: Vec<(String, bool)>,
        preview: FeatureDeletePreview,
        outcome: FeatureDeleteOutcome,
        preview_error: Option<String>,
        delete_error: Option<String>,
    }

    impl FakeFeatures {
        fn new() -> Self {
            Self {
                saved: Vec::new(),
                save_error: None,
                delete_calls: Vec::new(),
                preview: sample_preview(),
                outcome: sample_outcome(),
                preview_error: None,
                delete_error: None,
            }
        }
    }

    impl FeatureStore for FakeFeatures {
        fn save(&mut self, feature: Feature) -> Result<Feature, String> {
            if let Some(error) = &self.save_error {
                return Err(error.clone());
            }
            self.saved.push(feature.clone());
            Ok(feature)
        }
    }

    impl FeatureDeleter for FakeFeatures {
        fn delete_preview(&mut self, _id: &str) -> Result<FeatureDeletePreview, String> {
            if let Some(error) = &self.preview_error {
                return Err(error.clone());
            }
            Ok(self.preview.clone())
        }

        fn delete(&mut self, id: &str, force_dirty: bool) -> Result<FeatureDeleteOutcome, String> {
            self.delete_calls.push((id.to_string(), force_dirty));
            if let Some(error) = &self.delete_error {
                return Err(error.clone());
            }
            Ok(self.outcome.clone())
        }
    }

    #[test]
    fn create_workspace_rejects_empty_name_without_delegating() {
        let mut gateway = FakeWorkspaceGateway::new(Workspace::default());
        let error = create_workspace(
            &mut gateway,
            CreateWorkspaceInput {
                name: "   ".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(error, "Ponle un nombre al workspace.");
        assert!(gateway.create_calls.is_empty());
    }

    #[test]
    fn create_workspace_delegates_valid_name() {
        let workspace = Workspace {
            name: "Nuevo".into(),
            ..Workspace::default()
        };
        let mut gateway = FakeWorkspaceGateway::new(workspace);
        let result = create_workspace(
            &mut gateway,
            CreateWorkspaceInput {
                name: "Nuevo".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(result.workspace.name, "Nuevo");
        assert_eq!(gateway.create_calls.len(), 1);
        assert_eq!(gateway.create_calls[0].name, "Nuevo");
    }

    #[test]
    fn create_workspace_propagates_gateway_error() {
        let mut gateway = FakeWorkspaceGateway::new(Workspace::default());
        gateway.create_error = Some("ya existe".into());
        assert_eq!(
            create_workspace(
                &mut gateway,
                CreateWorkspaceInput {
                    name: "Nuevo".into(),
                    ..Default::default()
                },
            )
            .unwrap_err(),
            "ya existe"
        );
    }

    #[test]
    fn start_feature_confirms_expands_and_saves() {
        let mut gateway = FakeFeatures::new();
        let feature = start_feature(&mut gateway, make_feature(), 2000).unwrap();
        assert_eq!(feature.status, "confirmed");
        assert_eq!(feature.steps.len(), 6);
        assert_eq!(gateway.saved.len(), 1);
        assert_eq!(gateway.saved[0].id, "feat-1");
        assert_eq!(gateway.saved[0].status, "confirmed");
        assert_eq!(gateway.saved[0].steps, feature.steps);
        assert_eq!(gateway.saved[0].updated_at, 2000);
    }

    #[test]
    fn start_feature_does_not_save_without_brief() {
        let mut gateway = FakeFeatures::new();
        let draft = crate::core::domain::features::test_support::make_feature_with(|input| {
            input.brief = Some(" ".into())
        });
        assert_eq!(
            start_feature(&mut gateway, draft, 2000).unwrap_err(),
            "Describe la feature antes de confirmarla."
        );
        assert!(gateway.saved.is_empty());
    }

    #[test]
    fn start_feature_propagates_save_error() {
        let mut gateway = FakeFeatures::new();
        gateway.save_error = Some("disco lleno".into());
        assert_eq!(
            start_feature(&mut gateway, make_feature(), 2000).unwrap_err(),
            "disco lleno"
        );
        assert!(gateway.saved.is_empty());
    }

    #[test]
    fn repair_workspace_missing_worktree_confirms_and_repairs() {
        let workspace = make_workspace();
        let mut gateway = FakeWorkspaceGateway::new(workspace.clone());
        let mut confirm = FakeConfirm::new(true);
        let result = repair_workspace(&mut gateway, &mut confirm, &workspace).unwrap();

        match result {
            RepairWorkspaceResult::Repaired { outcome } => {
                assert_eq!(outcome.workspace.id, "w1");
            }
            RepairWorkspaceResult::NotRepaired => panic!("debería reparar"),
        }
        assert_eq!(gateway.repair_calls, vec!["w1"]);
        assert_eq!(confirm.messages.len(), 1);
        let message = &confirm.messages[0];
        assert!(message.contains("¿Reparar el workspace «Feature»?"));
        assert!(message.contains("/wt/feature"));
        assert!(message.contains("feature"));
        assert!(message.contains("No se borra nada"));
        assert!(message.to_lowercase().contains("recrear"));
        assert_eq!(confirm.options[0].title.as_deref(), Some("Reparar workspace"));
        assert_eq!(confirm.options[0].confirm_label.as_deref(), Some("Reparar"));
    }

    #[test]
    fn repair_workspace_rejected_confirmation_does_not_repair() {
        let workspace = make_workspace();
        let mut gateway = FakeWorkspaceGateway::new(workspace.clone());
        let mut confirm = FakeConfirm::new(false);
        let result = repair_workspace(&mut gateway, &mut confirm, &workspace).unwrap();
        assert!(matches!(result, RepairWorkspaceResult::NotRepaired));
        assert!(gateway.repair_calls.is_empty());
    }

    #[test]
    fn repair_workspace_only_accepts_worktree_mode() {
        for mode in [WorkspaceMode::Adhoc, WorkspaceMode::Principal] {
            let workspace = Workspace {
                mode,
                ..Workspace::default()
            };
            let mut gateway = FakeWorkspaceGateway::new(workspace.clone());
            let mut confirm = FakeConfirm::new(true);
            let error = repair_workspace(&mut gateway, &mut confirm, &workspace).unwrap_err();
            assert!(error.contains("worktree"));
            assert!(gateway.repair_calls.is_empty());
            assert!(confirm.messages.is_empty());
        }
    }

    #[test]
    fn repair_workspace_falls_back_to_project_path_and_saved_branch() {
        let workspace = Workspace {
            worktree_path: None,
            branch: None,
            project_path: "/proj/demo".into(),
            ..make_workspace()
        };
        let mut gateway = FakeWorkspaceGateway::new(workspace.clone());
        let mut confirm = FakeConfirm::new(true);
        repair_workspace(&mut gateway, &mut confirm, &workspace).unwrap();
        let message = &confirm.messages[0];
        assert!(message.contains("«/proj/demo»"));
        assert!(message.contains("«(rama guardada)»"));
    }

    #[test]
    fn repair_workspace_propagates_confirm_and_repair_errors() {
        let workspace = make_workspace();
        let mut gateway = FakeWorkspaceGateway::new(workspace.clone());
        let mut confirm = FakeConfirm::new(true);
        confirm.error = Some("diálogo roto".into());
        assert_eq!(
            repair_workspace(&mut gateway, &mut confirm, &workspace).unwrap_err(),
            "diálogo roto"
        );
        assert!(gateway.repair_calls.is_empty());

        let mut confirm = FakeConfirm::new(true);
        gateway.repair_error = Some("git roto".into());
        assert_eq!(
            repair_workspace(&mut gateway, &mut confirm, &workspace).unwrap_err(),
            "git roto"
        );
        assert_eq!(gateway.repair_calls, vec!["w1"]);
    }

    #[test]
    fn delete_feature_requests_preview_and_cleans_with_force_flag() {
        let mut gateway = FakeFeatures::new();
        let preview = delete_feature_preview(&mut gateway, "feat-1").unwrap();
        assert_eq!(preview.feature_id, "feat-1");
        let outcome = delete_feature(&mut gateway, "feat-1", true).unwrap();
        assert!(outcome.feature_deleted);
        assert_eq!(outcome.removed_worktrees, vec!["/data/features/feat-1/meta"]);
        assert_eq!(outcome.removed_branches, vec!["feature/demo"]);
        assert_eq!(gateway.delete_calls, vec![("feat-1".to_string(), true)]);

        delete_feature(&mut gateway, "feat-1", false).unwrap();
        assert_eq!(
            gateway.delete_calls,
            vec![("feat-1".to_string(), true), ("feat-1".to_string(), false)]
        );
    }

    #[test]
    fn delete_feature_propagates_errors_and_keeps_balanced_preview() {
        let mut gateway = FakeFeatures::new();
        gateway.preview_error = Some("no existe".into());
        assert_eq!(
            delete_feature_preview(&mut gateway, "feat-1").unwrap_err(),
            "no existe"
        );
        gateway.preview_error = None;
        gateway.delete_error = Some("ocupado".into());
        assert_eq!(
            delete_feature(&mut gateway, "feat-1", true).unwrap_err(),
            "ocupado"
        );
        assert_eq!(gateway.delete_calls, vec![("feat-1".to_string(), true)]);

        let skipped = FeatureDeleteSkip {
            repo_path: "/repos/web".into(),
            branch: "feature/demo".into(),
            reason: "publicada".into(),
        };
        assert_eq!(skipped.reason, "publicada");
    }

    // -----------------------------------------------------------------------
    // D5: LaunchStep, AdvanceStep, ApproveDecomposition y LaunchCoordinator
    // -----------------------------------------------------------------------

    fn test_runner(feature_id: &str) -> FeatureRunnerInfo {
        FeatureRunnerInfo {
            feature_id: feature_id.into(),
            profile_id: Some("coord".into()),
            directory: format!("/data/features/{feature_id}/web"),
            context_hash: "hash".into(),
            server: ServerInfo {
                workspace_id: feature_id.into(),
                context_hash: "hash".into(),
                base_url: "http://127.0.0.1:4100".into(),
                password: "pw".into(),
                port: 4100,
                pid: 10,
                model: None,
                models: Vec::new(),
            },
            warnings: Vec::new(),
        }
    }

    fn step_of<'a>(feature: &'a Feature, kind: &str) -> &'a FeatureStep {
        feature
            .steps
            .iter()
            .find(|step| step.step_type == kind)
            .unwrap_or_else(|| panic!("falta el paso {kind}"))
    }

    #[derive(Default)]
    struct FakePlanningGateway {
        saved: Vec<Feature>,
        last_saved: Option<Feature>,
        save_error: Option<String>,
        step_runner_calls: Vec<(String, String, String)>,
        step_runner: Option<FeatureRunnerInfo>,
        step_runner_error: Option<String>,
        runner_calls: Vec<(String, Option<String>)>,
        runner: Option<FeatureRunnerInfo>,
        runner_error: Option<String>,
        artifact_calls: Vec<(String, String, String)>,
        artifact_error: Option<String>,
        provision_calls: Vec<String>,
        provision_feature: Option<Feature>,
        provision_errors: Vec<String>,
        provision_warnings: Vec<String>,
        provision_error: Option<String>,
    }

    impl FeatureStore for FakePlanningGateway {
        fn save(&mut self, feature: Feature) -> Result<Feature, String> {
            if let Some(error) = &self.save_error {
                return Err(error.clone());
            }
            self.last_saved = Some(feature.clone());
            self.saved.push(feature.clone());
            Ok(feature)
        }
    }

    impl FeatureStepRunner for FakePlanningGateway {
        fn start_step_runner(
            &mut self,
            feature_id: &str,
            step_id: &str,
            profile_id: &str,
        ) -> Result<FeatureRunnerInfo, String> {
            self.step_runner_calls.push((
                feature_id.to_string(),
                step_id.to_string(),
                profile_id.to_string(),
            ));
            if let Some(error) = &self.step_runner_error {
                return Err(error.clone());
            }
            Ok(self
                .step_runner
                .clone()
                .unwrap_or_else(|| test_runner(feature_id)))
        }
    }

    impl FeatureRunner for FakePlanningGateway {
        fn start_runner(
            &mut self,
            feature_id: &str,
            profile_id: Option<&str>,
        ) -> Result<FeatureRunnerInfo, String> {
            self.runner_calls
                .push((feature_id.to_string(), profile_id.map(str::to_string)));
            if let Some(error) = &self.runner_error {
                return Err(error.clone());
            }
            Ok(self
                .runner
                .clone()
                .unwrap_or_else(|| test_runner(feature_id)))
        }
    }

    impl FeatureArtifacts for FakePlanningGateway {
        fn write_artifact(
            &mut self,
            feature_id: &str,
            name: &str,
            content: &str,
        ) -> Result<FeatureArtifact, String> {
            self.artifact_calls.push((
                feature_id.to_string(),
                name.to_string(),
                content.to_string(),
            ));
            if let Some(error) = &self.artifact_error {
                return Err(error.clone());
            }
            Ok(FeatureArtifact {
                name: name.to_string(),
                content: content.to_string(),
            })
        }
    }

    impl FeatureProvisioner for FakePlanningGateway {
        fn provision(&mut self, feature_id: &str) -> Result<FeatureProvisionOutcome, String> {
            self.provision_calls.push(feature_id.to_string());
            if let Some(error) = &self.provision_error {
                return Err(error.clone());
            }
            let feature = self
                .provision_feature
                .clone()
                .or_else(|| self.last_saved.clone())
                .ok_or_else(|| "no hay feature guardada".to_string())?;
            Ok(FeatureProvisionOutcome {
                feature,
                worktrees: Vec::new(),
                warnings: self.provision_warnings.clone(),
                errors: self.provision_errors.clone(),
                applied: Vec::new(),
                blocked: !self.provision_errors.is_empty(),
            })
        }
    }

    struct FakeProfiles {
        profiles: Vec<ProfileManifest>,
        error: Option<String>,
    }

    fn fake_profiles(profiles: Vec<ProfileManifest>) -> FakeProfiles {
        FakeProfiles {
            profiles,
            error: None,
        }
    }

    impl ProfileGateway for FakeProfiles {
        fn list(&mut self) -> Result<Vec<ProfileManifest>, String> {
            if let Some(error) = &self.error {
                return Err(error.clone());
            }
            Ok(self.profiles.clone())
        }
    }

    #[derive(Default)]
    struct FakeChat {
        create_calls: Vec<(String, SessionCreateInput)>,
        create_id: Option<String>,
        create_error: Option<String>,
        prompt_calls: Vec<(String, String)>,
        prompt_error: Option<String>,
        remove_calls: Vec<String>,
        remove_error: Option<String>,
    }

    impl ChatGateway for FakeChat {
        fn create_session(
            &mut self,
            server: &ServerInfo,
            input: &SessionCreateInput,
        ) -> Result<String, String> {
            self.create_calls
                .push((server.base_url.clone(), input.clone()));
            if let Some(error) = &self.create_error {
                return Err(error.clone());
            }
            Ok(self
                .create_id
                .clone()
                .unwrap_or_else(|| "ses-step".to_string()))
        }

        fn prompt_session(
            &mut self,
            _server: &ServerInfo,
            session_id: &str,
            text: &str,
        ) -> Result<(), String> {
            self.prompt_calls
                .push((session_id.to_string(), text.to_string()));
            if let Some(error) = &self.prompt_error {
                return Err(error.clone());
            }
            Ok(())
        }

        fn remove_session(
            &mut self,
            _server: &ServerInfo,
            session_id: &str,
        ) -> Result<(), String> {
            self.remove_calls.push(session_id.to_string());
            if let Some(error) = &self.remove_error {
                return Err(error.clone());
            }
            Ok(())
        }
    }

    #[test]
    fn launch_step_creates_session_saves_before_prompt_and_resolves_agent() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let mut runner = test_runner(&started.id);
        runner.profile_id = Some("implementador".into());
        runner.directory = "/data/features/feat-1/web".into();
        runner.server.model = Some("provider/model".into());
        let mut gateway = FakePlanningGateway {
            step_runner: Some(runner.clone()),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat {
            create_id: Some("ses-step".into()),
            ..Default::default()
        };

        let result = launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: started.clone(),
                step_id: &implement.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap();

        assert_eq!(
            gateway.step_runner_calls,
            vec![(
                started.id.clone(),
                implement.id.clone(),
                "implementador".to_string()
            )]
        );
        assert_eq!(chat.create_calls.len(), 1);
        let input = &chat.create_calls[0].1;
        assert_eq!(chat.create_calls[0].0, "http://127.0.0.1:4100");
        assert_eq!(input.directory, runner.directory);
        assert_eq!(input.title, feature_steps::step_session_title(&started, &implement));
        assert_eq!(input.agent.as_deref(), Some("implementer"));
        assert_eq!(
            input.model,
            Some(ModelRef {
                provider_id: "provider".into(),
                id: "model".into()
            })
        );
        assert_eq!(chat.prompt_calls.len(), 1);
        assert_eq!(chat.prompt_calls[0].0, "ses-step");
        assert!(chat.prompt_calls[0].1.contains("Flujo rápido"));

        let saved = result
            .feature
            .steps
            .iter()
            .find(|step| step.id == implement.id)
            .unwrap();
        assert_eq!(saved.session_id.as_deref(), Some("ses-step"));
        assert_eq!(saved.profile_id.as_deref(), Some("implementador"));
        assert_eq!(saved.agent_id.as_deref(), Some("implementer"));
        assert_eq!(saved.context_hash.as_deref(), Some("hash"));
        assert_eq!(saved.status, "running");
        assert_eq!(result.feature.status, "running");
    }

    #[test]
    fn launch_step_applies_profile_policy_step_over_agent_over_server() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let mut runner = test_runner(&started.id);
        runner.profile_id = Some("implementador".into());
        runner.server.model = Some("provider/fallback".into());
        let mut gateway = FakePlanningGateway {
            step_runner: Some(runner),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![ProfileManifest {
            model_policy: Some(ModelPolicy {
                agents: BTreeMap::from([("implementer".into(), "anthropic/claude".into())]),
                steps: BTreeMap::from([("implement".into(), "openai/gpt".into())]),
                escalation: None,
            }),
            ..make_profile()
        }]);
        let mut chat = FakeChat {
            create_id: Some("ses-policy".into()),
            ..Default::default()
        };

        launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: started,
                step_id: &implement.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap();

        let input = &chat.create_calls[0].1;
        assert_eq!(input.agent.as_deref(), Some("implementer"));
        assert_eq!(
            input.model,
            Some(ModelRef {
                provider_id: "openai".into(),
                id: "gpt".into()
            })
        );
        assert_eq!(chat.prompt_calls[0].0, "ses-policy");
        assert!(chat.prompt_calls[0].1.contains("modelo: openai/gpt"));
    }

    #[test]
    fn launch_step_without_step_rule_agent_model_wins_over_server() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let mut runner = test_runner(&started.id);
        runner.profile_id = Some("implementador".into());
        runner.server.model = Some("provider/fallback".into());
        let mut gateway = FakePlanningGateway {
            step_runner: Some(runner),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![ProfileManifest {
            model_policy: Some(ModelPolicy {
                agents: BTreeMap::from([("implementer".into(), "anthropic/claude".into())]),
                steps: BTreeMap::new(),
                escalation: None,
            }),
            ..make_profile()
        }]);
        let mut chat = FakeChat {
            create_id: Some("ses-agent".into()),
            ..Default::default()
        };

        launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: started,
                step_id: &implement.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap();

        assert_eq!(
            chat.create_calls[0].1.model,
            Some(ModelRef {
                provider_id: "anthropic".into(),
                id: "claude".into()
            })
        );
    }

    #[test]
    fn launch_step_reopens_saved_session_without_creating_another() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let with_session = Feature {
            steps: started
                .steps
                .iter()
                .map(|step| {
                    if step.id == implement.id {
                        FeatureStep {
                            session_id: Some("ses-old".into()),
                            profile_id: Some("implementador".into()),
                            context_hash: Some("hash".into()),
                            ..step.clone()
                        }
                    } else {
                        step.clone()
                    }
                })
                .collect(),
            ..started.clone()
        };
        let mut runner = test_runner(&started.id);
        runner.profile_id = Some("implementador".into());
        let mut gateway = FakePlanningGateway {
            step_runner: Some(runner),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![ProfileManifest {
            model_policy: Some(ModelPolicy {
                agents: BTreeMap::new(),
                steps: BTreeMap::from([("implement".into(), "openai/gpt".into())]),
                escalation: None,
            }),
            ..make_profile()
        }]);
        let mut chat = FakeChat::default();

        let result = launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: with_session.clone(),
                step_id: &implement.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap();

        assert!(chat.create_calls.is_empty());
        assert!(chat.prompt_calls.is_empty());
        assert_eq!(
            gateway.step_runner_calls,
            vec![(
                started.id.clone(),
                implement.id.clone(),
                "implementador".to_string()
            )]
        );
        assert_eq!(result.session_id, "ses-old");
        assert_eq!(result.feature.updated_at, with_session.updated_at);
        assert!(result.runner.warnings.is_empty());
    }

    #[test]
    fn launch_step_warns_when_saved_session_context_changed() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let with_session = Feature {
            steps: started
                .steps
                .iter()
                .map(|step| {
                    if step.id == implement.id {
                        FeatureStep {
                            session_id: Some("ses-old".into()),
                            profile_id: Some("implementador".into()),
                            context_hash: Some("old-hash".into()),
                            ..step.clone()
                        }
                    } else {
                        step.clone()
                    }
                })
                .collect(),
            ..started.clone()
        };
        let mut gateway = FakePlanningGateway {
            step_runner: Some(test_runner(&started.id)),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat::default();

        let result = launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: with_session,
                step_id: &implement.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap();

        assert_eq!(result.session_id, "ses-old");
        assert_eq!(
            result.runner.warnings,
            vec![
                "El contexto del paso cambió; la sesión guardada puede no estar en este servidor."
            ]
        );
    }

    #[test]
    fn launch_step_rejects_step_not_ready() {
        let started = make_started_feature();
        let recon = step_of(&started, "recon").clone();
        let mut gateway = FakePlanningGateway::default();
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat::default();

        let error = launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: started,
                step_id: &recon.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap_err();
        assert!(error.contains("dependencias pendientes"));
        assert!(gateway.step_runner_calls.is_empty());
    }

    #[test]
    fn launch_step_requires_a_profile() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let mut gateway = FakePlanningGateway::default();
        let mut profiles = fake_profiles(Vec::new());
        let mut chat = FakeChat::default();

        let error = launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: started,
                step_id: &implement.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap_err();
        assert_eq!(error, "Crea un perfil antes de lanzar la sesión del paso.");
        assert!(gateway.step_runner_calls.is_empty());
        assert!(chat.create_calls.is_empty());
    }

    #[test]
    fn launch_step_removes_new_session_when_save_fails() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let mut gateway = FakePlanningGateway {
            save_error: Some("disco lleno".into()),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat {
            create_id: Some("ses-step".into()),
            ..Default::default()
        };

        let error = launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: started.clone(),
                step_id: &implement.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap_err();
        assert_eq!(error, "disco lleno");
        assert_eq!(chat.remove_calls, vec!["ses-step".to_string()]);
        assert!(chat.prompt_calls.is_empty());
    }

    #[test]
    fn launch_step_keeps_saved_session_when_prompt_fails_and_propagates_runner_errors() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let mut gateway = FakePlanningGateway::default();
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat {
            create_id: Some("ses-step".into()),
            prompt_error: Some("envío roto".into()),
            ..Default::default()
        };

        let error = launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: started.clone(),
                step_id: &implement.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap_err();
        assert_eq!(error, "envío roto");
        assert_eq!(gateway.saved.len(), 1);
        assert!(chat.remove_calls.is_empty());

        let mut gateway = FakePlanningGateway {
            step_runner_error: Some("runner roto".into()),
            ..Default::default()
        };
        let mut chat = FakeChat::default();
        let error = launch_step(
            &mut gateway,
            &mut profiles,
            &mut chat,
            LaunchStepInput {
                feature: started,
                step_id: &implement.id,
                profile_id: None,
                default_profile_id: None,
                now: 3000,
            },
        )
        .unwrap_err();
        assert_eq!(error, "runner roto");
        assert!(chat.create_calls.is_empty());
        assert!(gateway.saved.is_empty());
    }

    #[test]
    fn advance_step_finishes_to_review_and_approves_to_done() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let running = Feature {
            steps: started
                .steps
                .iter()
                .map(|step| {
                    if step.id == implement.id {
                        FeatureStep {
                            status: "running".into(),
                            session_id: Some("ses-step".into()),
                            ..step.clone()
                        }
                    } else {
                        step.clone()
                    }
                })
                .collect(),
            ..started
        };
        let mut gateway = FakePlanningGateway::default();

        let review = advance_step(
            &mut gateway,
            running,
            &implement.id,
            AdvanceStepAction::Finish,
            3000,
        )
        .unwrap();
        assert_eq!(
            review
                .steps
                .iter()
                .find(|step| step.id == implement.id)
                .unwrap()
                .status,
            "awaiting-review"
        );
        let done = advance_step(
            &mut gateway,
            review,
            &implement.id,
            AdvanceStepAction::Approve,
            4000,
        )
        .unwrap();
        assert_eq!(
            done.steps
                .iter()
                .find(|step| step.id == implement.id)
                .unwrap()
                .status,
            "done"
        );
        assert_eq!(gateway.saved.len(), 2);
        assert_eq!(gateway.saved[0].updated_at, 3000);
        assert_eq!(gateway.saved[1].updated_at, 4000);
    }

    #[test]
    fn advance_step_rejects_finishing_a_pending_step() {
        let started = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement = step_of(&started, "implement").clone();
        let mut gateway = FakePlanningGateway::default();

        let error = advance_step(
            &mut gateway,
            started,
            &implement.id,
            AdvanceStepAction::Finish,
            3000,
        )
        .unwrap_err();
        assert!(error.contains("No se puede pasar"));
        assert!(gateway.saved.is_empty());
    }

    fn coordinator_runner(feature_id: &str) -> FeatureRunnerInfo {
        let mut runner = test_runner(feature_id);
        runner.profile_id = Some("coord".into());
        runner.directory = format!("/data/features/{feature_id}/web");
        runner
    }

    #[test]
    fn launch_coordinator_starts_runner_creates_session_and_saves_coordination() {
        let started = make_started_feature();
        let runner = coordinator_runner(&started.id);
        let mut gateway = FakePlanningGateway {
            runner: Some(runner.clone()),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat {
            create_id: Some("ses-coord".into()),
            ..Default::default()
        };

        let result = launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            started.clone(),
            Some("coord"),
            3000,
        )
        .unwrap();

        assert_eq!(
            gateway.runner_calls,
            vec![(started.id.clone(), Some("coord".to_string()))]
        );
        assert_eq!(chat.create_calls.len(), 1);
        let input = &chat.create_calls[0].1;
        assert_eq!(input.directory, runner.directory);
        assert_eq!(input.title, format!("Coordinación · {}", started.name));
        assert_eq!(input.agent, None);
        assert_eq!(input.model, None);
        assert_eq!(chat.prompt_calls.len(), 1);
        assert_eq!(chat.prompt_calls[0].0, "ses-coord");
        assert!(chat.prompt_calls[0].1.contains("Eres el coordinador"));

        let coordinate = step_of(&result.feature, "coordinate");
        assert_eq!(coordinate.session_id.as_deref(), Some("ses-coord"));
        assert_eq!(coordinate.profile_id.as_deref(), Some("coord"));
        assert_eq!(coordinate.status, "running");
        assert_eq!(result.feature.status, "running");
        assert_eq!(result.session_id, "ses-coord");
    }

    #[test]
    fn launch_coordinator_reuses_existing_session_without_reprompting() {
        let started = make_started_feature();
        let with_session = Feature {
            steps: started
                .steps
                .iter()
                .map(|step| {
                    if step.step_type == "coordinate" {
                        FeatureStep {
                            session_id: Some("ses-old".into()),
                            profile_id: Some("coord".into()),
                            ..step.clone()
                        }
                    } else {
                        step.clone()
                    }
                })
                .collect(),
            ..started.clone()
        };
        let mut gateway = FakePlanningGateway::default();
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat::default();

        let result = launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            with_session,
            None,
            3000,
        )
        .unwrap();

        assert!(chat.create_calls.is_empty());
        assert!(chat.prompt_calls.is_empty());
        assert_eq!(
            gateway.runner_calls,
            vec![(started.id.clone(), Some("coord".to_string()))]
        );
        assert_eq!(result.session_id, "ses-old");
        assert!(gateway.saved.is_empty());
    }

    #[test]
    fn launch_coordinator_applies_policy_and_resolves_agent() {
        let started = make_started_feature();
        let mut runner = coordinator_runner(&started.id);
        runner.server.model = Some("provider/fallback".into());
        let mut gateway = FakePlanningGateway {
            runner: Some(runner.clone()),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![ProfileManifest {
            id: "coord".into(),
            name: "Coord".into(),
            agents: vec!["coordinator".into()],
            model_policy: Some(ModelPolicy {
                agents: BTreeMap::from([("coordinator".into(), "anthropic/claude".into())]),
                steps: BTreeMap::from([("coordinate".into(), "openai/gpt".into())]),
                escalation: None,
            }),
            ..make_profile()
        }]);
        let mut chat = FakeChat {
            create_id: Some("ses-coord".into()),
            ..Default::default()
        };

        let result = launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            started.clone(),
            Some("coord"),
            3000,
        )
        .unwrap();

        let input = &chat.create_calls[0].1;
        assert_eq!(input.title, format!("Coordinación · {}", started.name));
        assert_eq!(input.agent.as_deref(), Some("coordinator"));
        assert_eq!(
            input.model,
            Some(ModelRef {
                provider_id: "openai".into(),
                id: "gpt".into()
            })
        );
        let coordinate = step_of(&result.feature, "coordinate");
        assert_eq!(coordinate.session_id.as_deref(), Some("ses-coord"));
        assert_eq!(coordinate.profile_id.as_deref(), Some("coord"));
        assert_eq!(coordinate.agent_id.as_deref(), Some("coordinator"));
    }

    #[test]
    fn launch_coordinator_agent_model_wins_over_server_and_no_policy_keeps_server() {
        let started = make_started_feature();
        let mut runner = coordinator_runner(&started.id);
        runner.server.model = Some("provider/fallback".into());
        let mut gateway = FakePlanningGateway {
            runner: Some(runner.clone()),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![ProfileManifest {
            id: "coord".into(),
            name: "Coord".into(),
            agents: vec!["coordinator".into()],
            model_policy: Some(ModelPolicy {
                agents: BTreeMap::from([("coordinator".into(), "anthropic/claude".into())]),
                steps: BTreeMap::new(),
                escalation: None,
            }),
            ..make_profile()
        }]);
        let mut chat = FakeChat {
            create_id: Some("ses-coord".into()),
            ..Default::default()
        };
        launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            started.clone(),
            Some("coord"),
            3000,
        )
        .unwrap();
        assert_eq!(
            chat.create_calls[0].1.model,
            Some(ModelRef {
                provider_id: "anthropic".into(),
                id: "claude".into()
            })
        );

        let mut gateway = FakePlanningGateway {
            runner: Some(runner),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![ProfileManifest {
            id: "coord".into(),
            name: "Coord".into(),
            agents: Vec::new(),
            model_policy: None,
            ..make_profile()
        }]);
        let mut chat = FakeChat {
            create_id: Some("ses-coord".into()),
            ..Default::default()
        };
        launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            started,
            Some("coord"),
            3000,
        )
        .unwrap();
        assert_eq!(
            chat.create_calls[0].1.model,
            Some(ModelRef {
                provider_id: "provider".into(),
                id: "fallback".into()
            })
        );
    }

    #[test]
    fn launch_coordinator_rejects_fast_flow_and_missing_coordinate_step() {
        let fast = make_started_feature_with(|input| input.kind = "hotfix".into(), 2000);
        let mut gateway = FakePlanningGateway::default();
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat::default();
        let error = launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            fast,
            Some("coord"),
            3000,
        )
        .unwrap_err();
        assert_eq!(error, "El flujo rápido no tiene coordinador.");
        assert!(gateway.runner_calls.is_empty());

        let mut standard = make_started_feature();
        standard.steps.retain(|step| step.step_type != "coordinate");
        let error = launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            standard,
            Some("coord"),
            3000,
        )
        .unwrap_err();
        assert_eq!(error, "La feature no tiene paso de coordinación.");
        assert!(gateway.runner_calls.is_empty());
    }

    #[test]
    fn launch_coordinator_propagates_runner_profile_and_prompt_errors() {
        let started = make_started_feature();
        let mut gateway = FakePlanningGateway {
            runner_error: Some("runner roto".into()),
            ..Default::default()
        };
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat::default();
        let error = launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            started.clone(),
            Some("coord"),
            3000,
        )
        .unwrap_err();
        assert_eq!(error, "runner roto");
        assert!(chat.create_calls.is_empty());

        let mut gateway = FakePlanningGateway::default();
        let mut profiles = FakeProfiles {
            profiles: vec![make_profile()],
            error: Some("perfiles rotos".into()),
        };
        let error = launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            started.clone(),
            Some("coord"),
            3000,
        )
        .unwrap_err();
        assert_eq!(error, "perfiles rotos");
        assert!(chat.create_calls.is_empty());

        let mut gateway = FakePlanningGateway::default();
        let mut profiles = fake_profiles(vec![make_profile()]);
        let mut chat = FakeChat {
            create_id: Some("ses-coord".into()),
            prompt_error: Some("envío roto".into()),
            ..Default::default()
        };
        let error = launch_coordinator(
            &mut gateway,
            &mut profiles,
            &mut chat,
            started,
            Some("coord"),
            3000,
        )
        .unwrap_err();
        assert_eq!(error, "envío roto");
        assert_eq!(gateway.saved.len(), 1);
    }

    #[test]
    fn approve_decomposition_writes_artifact_refreshes_steps_and_provisions_new_targets() {
        let started = make_started_feature();
        let content = r#"```feature-decomposition
{
  "requestTargets": [{ "name": "Back", "repoPath": "/repos/back", "scopes": ["api"] }],
  "proposeSteps": [{ "targetId": "target-web", "scopes": ["src"] }]
}
```"#;
        let mut gateway = FakePlanningGateway::default();

        let result = approve_decomposition(&mut gateway, started.clone(), content, 3000).unwrap();

        assert_eq!(
            gateway.artifact_calls,
            vec![(
                started.id.clone(),
                "DECOMPOSITION.md".to_string(),
                content.to_string()
            )]
        );
        assert_eq!(result.added_targets, 1);
        assert_eq!(gateway.provision_calls, vec![started.id.clone()]);
        let back = result
            .feature
            .targets
            .iter()
            .find(|target| target.name == "Back")
            .unwrap();
        assert_eq!(back.relative_path, "back");
        let coordinate = step_of(&result.feature, "coordinate");
        assert_eq!(coordinate.status, "done");
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn approve_decomposition_rejects_invalid_block_without_side_effects() {
        let started = make_started_feature();
        let mut gateway = FakePlanningGateway::default();

        let error = approve_decomposition(&mut gateway, started, "# sin bloque", 3000).unwrap_err();
        assert!(error.contains("feature-decomposition"));
        assert!(gateway.artifact_calls.is_empty());
        assert!(gateway.saved.is_empty());
        assert!(gateway.provision_calls.is_empty());
    }

    #[test]
    fn approve_decomposition_rejects_fast_flow_and_propagates_artifact_save_and_provision_errors() {
        let fast = make_started_feature_with(|input| input.kind = "hotfix".into(), 2000);
        let mut gateway = FakePlanningGateway::default();
        let content = "```feature-decomposition\n{}\n```";
        let error = approve_decomposition(&mut gateway, fast, content, 3000).unwrap_err();
        assert!(error.contains("flujo rápido"));
        assert!(gateway.artifact_calls.is_empty());

        let started = make_started_feature();
        let mut gateway = FakePlanningGateway {
            artifact_error: Some("disco roto".into()),
            ..Default::default()
        };
        let error =
            approve_decomposition(&mut gateway, started.clone(), content, 3000).unwrap_err();
        assert_eq!(error, "disco roto");
        assert!(gateway.saved.is_empty());

        let mut gateway = FakePlanningGateway {
            save_error: Some("guardado roto".into()),
            ..Default::default()
        };
        let error =
            approve_decomposition(&mut gateway, started.clone(), content, 3000).unwrap_err();
        assert_eq!(error, "guardado roto");
        assert!(gateway.provision_calls.is_empty());
    }

    #[test]
    fn approve_decomposition_combines_provision_errors_and_warnings_and_skips_without_new_targets() {
        let started = make_started_feature();
        let content = r#"```feature-decomposition
{
  "requestTargets": [{ "name": "Back", "repoPath": "/repos/back", "scopes": ["api"] }]
}
```"#;
        let mut gateway = FakePlanningGateway {
            provision_errors: vec!["error de bootstrap".into()],
            provision_warnings: vec!["aviso de git".into()],
            ..Default::default()
        };
        let result = approve_decomposition(&mut gateway, started.clone(), content, 3000).unwrap();
        assert_eq!(result.added_targets, 1);
        assert_eq!(result.warnings, vec!["error de bootstrap", "aviso de git"]);

        let no_new_targets = r#"```feature-decomposition
{
  "proposeSteps": [{ "targetId": "target-web", "scopes": ["src"] }]
}
```"#;
        let mut gateway = FakePlanningGateway::default();
        let result =
            approve_decomposition(&mut gateway, started.clone(), no_new_targets, 3000).unwrap();
        assert_eq!(result.added_targets, 0);
        assert!(gateway.provision_calls.is_empty());

        let mut gateway = FakePlanningGateway {
            provision_error: Some("provisión rota".into()),
            ..Default::default()
        };
        let error = approve_decomposition(&mut gateway, started, content, 3000).unwrap_err();
        assert_eq!(error, "provisión rota");
        assert_eq!(gateway.saved.len(), 1);
    }
}
