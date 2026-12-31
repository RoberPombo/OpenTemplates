//! Coordinador y descomposición desde la UI.
//!
//! El encargo, la validación de `DECOMPOSITION.md` y los casos de uso
//! `launch_coordinator` / `approve_decomposition` viven en
//! `core::domain::features`; aquí se conectan con el runner y el servidor
//! opencode reales, y se mapea el estado para el panel de Slint.

use std::sync::Arc;

use crate::core::chat_client::ChatClient;
use crate::core::commands::features as cmd_features;
use crate::core::domain::features::coordinator::{
    DECOMPOSITION_FILE, coordinator_prompt, decomposition_template,
};
use crate::core::domain::features::decomposition::parse_decomposition;
use crate::core::domain::features::usecases::{
    self, ChatGateway, FeatureArtifacts, FeatureProvisioner, FeatureRunner, FeatureStore,
    ProfileGateway, SessionCreateInput,
};
use crate::core::feature_runner;
use crate::core::model::{
    Feature, FeatureArtifact, FeatureProvisionOutcome, FeatureRunnerInfo, ProfileManifest,
    ServerInfo,
};
use crate::core::state::AppState;
use crate::CoordinatorView;
use crate::app::features::FeatureSnapshot;

use super::features as features_ui;

#[derive(Debug, Clone)]
pub struct CoordinatorResult {
    pub snapshot: FeatureSnapshot,
    pub feature: Feature,
    pub session_id: Option<String>,
    pub summary: String,
}

/// Mapea la feature y sus artefactos al panel del coordinador.
pub fn view(feature: &Feature, artifacts: &[FeatureArtifact]) -> CoordinatorView {
    let prompt = coordinator_prompt(feature)
        .unwrap_or_else(|| "El flujo rápido no tiene coordinador.".to_string());
    let coordinate = feature
        .steps
        .iter()
        .find(|step| step.step_type == "coordinate");
    let session_id = coordinate
        .and_then(|step| step.session_id.clone())
        .filter(|id| !id.is_empty());
    let status = match (feature.flow.as_str(), coordinate, &session_id) {
        ("fast", _, _) => "Flujo rápido: sin coordinador.".to_string(),
        (_, None, _) => "Confirma la feature y prepara los pasos para lanzar el coordinador."
            .to_string(),
        (_, Some(step), Some(id)) => format!(
            "Sesión del coordinador: {} · paso {}",
            id,
            crate::core::domain::features::step_label(feature, step)
        ),
        (_, Some(step), None) => format!(
            "Coordinador pendiente de lanzar · paso {} ({})",
            crate::core::domain::features::step_label(feature, step),
            step.status
        ),
    };
    let artifact = artifacts
        .iter()
        .find(|artifact| artifact.name == DECOMPOSITION_FILE)
        .map(|artifact| artifact.content.clone());
    let can_launch = feature.flow == "standard" && coordinate.is_some();
    let decomposition = match artifact {
        Some(content) => content,
        None if can_launch => decomposition_template(feature),
        None => String::new(),
    };
    let preview = if !can_launch {
        status.clone()
    } else {
        decomposition_preview(&decomposition)
    };
    let preview_ok = can_launch && parse_decomposition(&decomposition).is_ok();
    CoordinatorView {
        feature_id: feature.id.as_str().into(),
        prompt: prompt.into(),
        status: status.into(),
        decomposition: decomposition.into(),
        preview: preview.into(),
        preview_ok,
        can_launch,
        session_id: session_id.unwrap_or_default().into(),
    }
}

/// Resumen legible de si el contenido actual de la descomposición se puede
/// aprobar y qué propone.
pub fn decomposition_preview(content: &str) -> String {
    match parse_decomposition(content) {
        Ok(proposal) => format!(
            "Propuesta válida: {} target(s) nuevo(s), {} paso(s) propuesto(s).",
            proposal.request_targets.len(),
            proposal.propose_steps.len()
        ),
        Err(error) => format!("Propuesta pendiente: {error}"),
    }
}

struct PlanningGateway<'a> {
    state: &'a AppState,
    handle: Option<tokio::runtime::Handle>,
}

impl FeatureStore for PlanningGateway<'_> {
    fn save(&mut self, feature: Feature) -> Result<Feature, String> {
        cmd_features::save_feature(self.state, feature)
    }
}

impl FeatureRunner for PlanningGateway<'_> {
    fn start_runner(
        &mut self,
        feature_id: &str,
        profile_id: Option<&str>,
    ) -> Result<FeatureRunnerInfo, String> {
        let handle = self
            .handle
            .as_ref()
            .ok_or_else(|| "No hay runtime de Tokio para arrancar el coordinador.".to_string())?;
        handle.block_on(feature_runner::start_feature_runner(
            self.state,
            feature_id.to_string(),
            profile_id.map(str::to_string),
        ))
    }
}

impl FeatureArtifacts for PlanningGateway<'_> {
    fn write_artifact(
        &mut self,
        feature_id: &str,
        name: &str,
        content: &str,
    ) -> Result<FeatureArtifact, String> {
        cmd_features::write_feature_artifact(
            self.state,
            feature_id.to_string(),
            name.to_string(),
            content.to_string(),
        )
    }
}

impl FeatureProvisioner for PlanningGateway<'_> {
    fn provision(&mut self, feature_id: &str) -> Result<FeatureProvisionOutcome, String> {
        cmd_features::provision_feature(self.state, feature_id.to_string())
    }
}

struct StateProfiles<'a> {
    state: &'a AppState,
}

impl ProfileGateway for StateProfiles<'_> {
    fn list(&mut self) -> Result<Vec<ProfileManifest>, String> {
        Ok(self
            .state
            .profiles
            .lock()
            .map_err(|_| "estado bloqueado".to_string())?
            .clone())
    }
}

struct RealChatGateway {
    handle: tokio::runtime::Handle,
}

impl ChatGateway for RealChatGateway {
    fn create_session(
        &mut self,
        server: &ServerInfo,
        input: &SessionCreateInput,
    ) -> Result<String, String> {
        let client = ChatClient::from_server(server)?;
        let model = input
            .model
            .as_ref()
            .map(|model| format!("{}/{}", model.provider_id, model.id));
        let session = self.handle.block_on(client.create_session(
            &input.directory,
            &input.title,
            model.as_deref(),
        ))?;
        Ok(session.id)
    }

    fn prompt_session(
        &mut self,
        server: &ServerInfo,
        session_id: &str,
        text: &str,
    ) -> Result<(), String> {
        let client = ChatClient::from_server(server)?;
        self.handle.block_on(client.send_message(session_id, text))
    }

    fn remove_session(&mut self, server: &ServerInfo, session_id: &str) -> Result<(), String> {
        let client = ChatClient::from_server(server)?;
        self.handle.block_on(client.delete_session(session_id))
    }
}

/// Lanza el coordinador con un gateway ya construido (tests y adaptadores).
pub fn launch_coordinator_with<F, P, C>(
    state: &AppState,
    features: &mut F,
    profiles: &mut P,
    chat: &mut C,
    feature: Feature,
    profile_id: Option<&str>,
    now: u64,
) -> Result<CoordinatorResult, String>
where
    F: FeatureStore + FeatureRunner,
    P: ProfileGateway,
    C: ChatGateway,
{
    let launched =
        usecases::launch_coordinator(features, profiles, chat, feature, profile_id, now)?;
    let snapshot = features_ui::refresh(state, Some(&launched.feature.id))?;
    let mut lines = vec![format!(
        "Coordinador lanzado en la sesión {}.",
        launched.session_id
    )];
    for warning in &launched.runner.warnings {
        lines.push(format!("Aviso: {warning}"));
    }
    Ok(CoordinatorResult {
        snapshot,
        feature: launched.feature,
        session_id: Some(launched.session_id),
        summary: lines.join("\n"),
    })
}

/// Lanza el coordinador real: arranca su contexto/servidor y crea la sesión
/// opencode con el encargo del dominio.
pub async fn launch_coordinator(
    state: Arc<AppState>,
    feature_id: String,
    profile_id: Option<String>,
    now: u64,
) -> Result<CoordinatorResult, String> {
    let handle = tokio::runtime::Handle::current();
    tokio::task::spawn_blocking(move || {
        let feature = cmd_features::feature_of(&state, &feature_id)?;
        let mut features = PlanningGateway {
            state: &state,
            handle: Some(handle.clone()),
        };
        let mut profiles = StateProfiles { state: &state };
        let mut chat = RealChatGateway { handle };
        launch_coordinator_with(
            &state,
            &mut features,
            &mut profiles,
            &mut chat,
            feature,
            profile_id.as_deref(),
            now,
        )
    })
    .await
    .map_err(|error| format!("No se pudo lanzar el coordinador: {error}"))?
}

/// Aprueba `DECOMPOSITION.md` con el dominio: valida, guarda el artefacto,
/// refresca el grafo y provisiona los targets nuevos.
pub fn approve_decomposition(
    state: &AppState,
    feature_id: &str,
    content: &str,
    now: u64,
) -> Result<CoordinatorResult, String> {
    let feature = cmd_features::feature_of(state, feature_id)?;
    let mut gateway = PlanningGateway {
        state,
        handle: None,
    };
    let approval = usecases::approve_decomposition(&mut gateway, feature, content, now)?;
    let snapshot = features_ui::refresh(state, Some(&approval.feature.id))?;
    let mut lines = vec![format!(
        "Descomposición aprobada: {} target(s) nuevo(s).",
        approval.added_targets
    )];
    for warning in &approval.warnings {
        lines.push(format!("Aviso: {warning}"));
    }
    Ok(CoordinatorResult {
        snapshot,
        feature: approval.feature,
        session_id: None,
        summary: lines.join("\n"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::features::{FeatureForm, confirm_and_start, save_feature_form};
    use crate::core::domain::features::model::CreateFeatureInput;
    use crate::core::domain::features::{create_feature_draft, start_feature};
    use crate::core::model::ServerInfo;
    use std::fs;
    use std::path::PathBuf;

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-coordinator-ui-{label}-{}",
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
            instructions: "Instrucciones".into(),
            root_name: String::new(),
            root_path: String::new(),
            targets: "web | /tmp/repo-web | .".into(),
            ..FeatureForm::default()
        }
    }

    fn started_feature(state: &AppState) -> Feature {
        let saved = save_feature_form(state, &form("Checkout")).unwrap();
        confirm_and_start(state, &saved.feature.id)
            .unwrap()
            .feature
    }

    #[test]
    fn mapea_prompt_estado_y_descomposicion_por_defecto() {
        let root = temp_root("vista");
        let state = AppState::load(root.join("data"));
        let feature = started_feature(&state);

        let mapped = view(&feature, &[]);
        assert!(mapped.can_launch);
        assert!(mapped.prompt.as_str().contains("Eres el coordinador"));
        assert!(mapped.status.as_str().contains("pendiente de lanzar"));
        assert!(mapped.decomposition.as_str().contains("feature-decomposition"));
        assert!(mapped.preview.as_str().contains("Propuesta válida"));
        assert!(mapped.preview_ok);
        assert_eq!(mapped.session_id.as_str(), "");

        let artifact = vec![FeatureArtifact {
            name: DECOMPOSITION_FILE.into(),
            content: "# Plan\n\n```feature-decomposition\n{\"proposeSteps\":[]}\n```\n".into(),
        }];
        let mapped = view(&feature, &artifact);
        assert!(mapped.decomposition.as_str().contains("# Plan"));
        assert!(mapped.preview.as_str().contains("Propuesta válida"));

        let invalid = vec![FeatureArtifact {
            name: DECOMPOSITION_FILE.into(),
            content: "sin bloque".into(),
        }];
        let mapped = view(&feature, &invalid);
        assert!(mapped.preview.as_str().contains("Propuesta pendiente"));
        assert!(!mapped.preview_ok);

        let fast = create_feature_draft(CreateFeatureInput {
            id: "rapida".into(),
            name: "Rápida".into(),
            kind: "hotfix".into(),
            brief: Some("brief".into()),
            directory: root
                .join("data")
                .join("features/rapida")
                .to_string_lossy()
                .to_string(),
            targets: vec![
                crate::core::domain::features::model::FeatureTargetInput {
                    name: "web".into(),
                    repo_path: "/tmp/repo-web".into(),
                    scopes: vec![".".into()],
                    ..Default::default()
                },
            ],
            now: 1,
            ..Default::default()
        })
        .unwrap();
        let fast = start_feature(fast, 2).unwrap();
        let mapped = view(&fast, &[]);
        assert!(!mapped.can_launch);
        assert!(mapped.prompt.as_str().contains("flujo rápido"));
        assert!(mapped.status.as_str().contains("sin coordinador"));

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn aprueba_descomposicion_con_temporal_y_rechaza_bloque_invalido() {
        let root = temp_root("aprobar");
        let state = AppState::load(root.join("data"));
        let feature = started_feature(&state);
        let target_id = feature.targets[0].id.clone();
        let content = format!(
            "# Plan\n\n```feature-decomposition\n{{\n  \"proposeSteps\": [{{ \"targetId\": \"{target_id}\", \"scopes\": [\"src\", \"tests\"] }}]\n}}\n```\n"
        );

        let result =
            approve_decomposition(&state, &feature.id, &content, 5000).unwrap();
        assert!(result.summary.contains("Descomposición aprobada"));
        assert_eq!(result.feature.status, "running");
        let coordinate = result
            .feature
            .steps
            .iter()
            .find(|step| step.step_type == "coordinate")
            .unwrap();
        assert_eq!(coordinate.status, "done");
        assert_eq!(result.feature.targets[0].scopes.len(), 2);
        let detail = result.snapshot.detail.as_ref().unwrap();
        assert!(
            detail
                .artifacts
                .iter()
                .any(|artifact| artifact.name == DECOMPOSITION_FILE
                    && artifact.content.contains("proposeSteps"))
        );
        assert_eq!(
            cmd_features::feature_artifacts(&state, feature.id.clone()).unwrap()[0].name,
            DECOMPOSITION_FILE
        );

        let before = cmd_features::feature_of(&state, &feature.id).unwrap();
        let error = approve_decomposition(&state, &feature.id, "# sin bloque", 6000).unwrap_err();
        assert!(error.contains("feature-decomposition"), "{error}");
        let after = cmd_features::feature_of(&state, &feature.id).unwrap();
        assert_eq!(before.updated_at, after.updated_at);
        assert_eq!(before.steps, after.steps);

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    fn runner_info(feature_id: &str) -> FeatureRunnerInfo {
        FeatureRunnerInfo {
            feature_id: feature_id.into(),
            profile_id: Some("coord".into()),
            directory: "/tmp/feature".into(),
            context_hash: "hash".into(),
            server: ServerInfo {
                workspace_id: feature_id.into(),
                context_hash: "hash".into(),
                base_url: "http://127.0.0.1:4100".into(),
                password: "pw".into(),
                port: 4100,
                pid: 1,
                model: None,
                models: Vec::new(),
            },
            warnings: vec!["aviso de prueba".into()],
        }
    }

    struct FakeFeatures<'a> {
        state: &'a AppState,
        runner_calls: Vec<(String, Option<String>)>,
    }

    impl FeatureStore for FakeFeatures<'_> {
        fn save(&mut self, feature: Feature) -> Result<Feature, String> {
            cmd_features::save_feature(self.state, feature)
        }
    }

    impl FeatureRunner for FakeFeatures<'_> {
        fn start_runner(
            &mut self,
            feature_id: &str,
            profile_id: Option<&str>,
        ) -> Result<FeatureRunnerInfo, String> {
            self.runner_calls
                .push((feature_id.to_string(), profile_id.map(str::to_string)));
            Ok(runner_info(feature_id))
        }
    }

    struct FakeProfiles;

    impl ProfileGateway for FakeProfiles {
        fn list(&mut self) -> Result<Vec<ProfileManifest>, String> {
            Ok(Vec::new())
        }
    }

    #[derive(Default)]
    struct FakeChat {
        created: Vec<SessionCreateInput>,
        prompts: Vec<(String, String)>,
    }

    impl ChatGateway for FakeChat {
        fn create_session(
            &mut self,
            _server: &ServerInfo,
            input: &SessionCreateInput,
        ) -> Result<String, String> {
            self.created.push(input.clone());
            Ok("ses-coord".into())
        }

        fn prompt_session(
            &mut self,
            _server: &ServerInfo,
            session_id: &str,
            text: &str,
        ) -> Result<(), String> {
            self.prompts.push((session_id.to_string(), text.to_string()));
            Ok(())
        }

        fn remove_session(&mut self, _server: &ServerInfo, _session_id: &str) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn lanza_coordinador_con_mocks_y_persiste_la_sesion() {
        let root = temp_root("lanzar");
        let state = AppState::load(root.join("data"));
        let feature = started_feature(&state);
        let mut features = FakeFeatures {
            state: &state,
            runner_calls: Vec::new(),
        };
        let mut profiles = FakeProfiles;
        let mut chat = FakeChat::default();

        let result = launch_coordinator_with(
            &state,
            &mut features,
            &mut profiles,
            &mut chat,
            feature.clone(),
            None,
            7000,
        )
        .unwrap();

        assert_eq!(
            features.runner_calls,
            vec![(feature.id.clone(), None)]
        );
        assert_eq!(chat.created.len(), 1);
        assert_eq!(chat.created[0].title, "Coordinación · Checkout");
        assert_eq!(chat.prompts[0].0, "ses-coord");
        assert!(chat.prompts[0].1.contains("Eres el coordinador"));
        assert_eq!(result.session_id.as_deref(), Some("ses-coord"));
        assert!(result.summary.contains("ses-coord"));
        assert!(result.summary.contains("aviso de prueba"));
        let coordinate = result
            .feature
            .steps
            .iter()
            .find(|step| step.step_type == "coordinate")
            .unwrap();
        assert_eq!(coordinate.session_id.as_deref(), Some("ses-coord"));
        assert_eq!(coordinate.status, "running");
        let detail = result.snapshot.detail.as_ref().unwrap();
        assert_eq!(
            detail
                .feature
                .steps
                .iter()
                .find(|step| step.step_type == "coordinate")
                .unwrap()
                .session_id
                .as_deref(),
            Some("ses-coord")
        );
        let view = view(&detail.feature, &detail.artifacts);
        assert!(view.status.as_str().contains("ses-coord"));
        assert_eq!(view.session_id.as_str(), "ses-coord");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lanzamiento_real_rechaza_flujo_rapido_sin_tocar_red() {
        let root = temp_root("real-rapida");
        let state = AppState::load(root.join("data"));
        let fast = create_feature_draft(CreateFeatureInput {
            id: "rapida".into(),
            name: "Rápida".into(),
            kind: "hotfix".into(),
            brief: Some("brief".into()),
            directory: root
                .join("data")
                .join("features/rapida")
                .to_string_lossy()
                .to_string(),
            targets: vec![
                crate::core::domain::features::model::FeatureTargetInput {
                    name: "web".into(),
                    repo_path: "/tmp/repo-web".into(),
                    scopes: vec![".".into()],
                    ..Default::default()
                },
            ],
            now: 1,
            ..Default::default()
        })
        .unwrap();
        let fast = crate::core::domain::features::start_feature(fast, 2).unwrap();
        let fast = cmd_features::save_feature(&state, fast).unwrap();
        let state = Arc::new(state);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let error = runtime
            .block_on(launch_coordinator(
                Arc::clone(&state),
                fast.id.clone(),
                None,
                10,
            ))
            .unwrap_err();
        assert!(error.contains("flujo rápido"), "{error}");
        drop(runtime);
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
