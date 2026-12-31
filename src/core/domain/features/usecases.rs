//! Casos de uso de features, portados de `OpenConfApp/src/domain/usecases`:
//! `CreateWorkspace`, `StartFeature`, `RepairWorkspace` y `DeleteFeature`.
//!
//! Adaptación a Rust: los gateways TS (clases con métodos async) aquí son
//! traits síncronos que solo declaran los métodos que usan estos casos de uso;
//! el adaptador real son los comandos de `core::commands`, y las pruebas usan
//! dobles en memoria. Las funciones son libres y reciben el gateway por
//! `&mut`, sin estado propio.

use crate::core::domain::features::flow;
use crate::core::domain::workspace::workspace_name_error;
use crate::core::model::{
    ConfigOutcome, CreateWorkspaceInput, Feature, FeatureDeleteOutcome, FeatureDeletePreview,
    Workspace, WorkspaceMode,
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
    Repaired { outcome: ConfigOutcome },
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
    Ok(RepairWorkspaceResult::Repaired { outcome })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::features::test_support::make_feature;
    use crate::core::model::FeatureDeleteSkip;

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
        let mut workspace = Workspace::default();
        workspace.name = "Nuevo".into();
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
}
