//! Sesiones por paso: perfil, agente, worktree, artefacto y encargo; cuándo se
//! puede lanzar y cómo se cierra. Portado de
//! `OpenConfApp/src/domain/features/steps.ts`.

use crate::core::domain::features::flow::{ready_steps, step_label};
use crate::core::domain::features::model::{
    root_directory, target_directory, transition_step,
};
use crate::core::domain::shared::paths::slugify;
use crate::core::model::{Feature, FeatureStep, FeatureTarget, ProfileManifest};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepRole {
    pub label: &'static str,
    pub profile_hints: &'static [&'static str],
    pub agent_hints: &'static [&'static str],
}

const COORD_HINTS: &[&str] = &["coordinador", "coordinator"];
const RECON_HINTS: &[&str] = &["recon", "explorador", "explorer", "research"];
const PLAN_HINTS: &[&str] = &["plan", "planificador", "planner"];
const IMPLEMENT_HINTS: &[&str] = &["implement", "implementador", "implementer", "dev"];
const VERIFY_HINTS: &[&str] = &["verify", "verificador", "verifier", "qa"];
const INTEGRATE_HINTS: &[&str] = &["integrate", "integrador", "integrator", "release"];

pub fn step_role(step_type: &str) -> Option<StepRole> {
    let (label, hints) = match step_type {
        "coordinate" => ("coordinador", COORD_HINTS),
        "recon" => ("explorador", RECON_HINTS),
        "plan" => ("planificador", PLAN_HINTS),
        "implement" => ("implementador", IMPLEMENT_HINTS),
        "verify" => ("verificador", VERIFY_HINTS),
        "integrate" => ("integrador", INTEGRATE_HINTS),
        _ => return None,
    };
    Some(StepRole {
        label,
        profile_hints: hints,
        agent_hints: hints,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepProfileRef {
    pub id: String,
    pub name: String,
}

pub struct StepLaunchContext<'a> {
    pub profile: Option<&'a ProfileManifest>,
    pub agent_id: Option<&'a str>,
    pub model: Option<&'a str>,
    pub directory: &'a str,
}

pub fn step_target<'a>(feature: &'a Feature, step: &FeatureStep) -> Option<&'a FeatureTarget> {
    let target_id = step.target_id.as_deref()?;
    feature.targets.iter().find(|target| target.id == target_id)
}

/// Ruta del scope relativa al worktree del target; `.` para el repo entero.
pub fn step_scope_path(feature: &Feature, step: &FeatureStep) -> String {
    let Some(target) = step_target(feature, step) else {
        return ".".into();
    };
    let Some(scope_id) = step.scope_id.as_deref() else {
        return ".".into();
    };
    target
        .scopes
        .iter()
        .find(|scope| scope.id == scope_id)
        .map(|scope| scope.path.clone())
        .unwrap_or_else(|| ".".into())
}

/// Worktree donde corre la sesión. Los pasos de feature (coordinación e
/// integración) viven en la raíz; el resto, en el worktree de su target.
pub fn step_directory(feature: &Feature, step: &FeatureStep) -> String {
    if let Some(target) = step_target(feature, step) {
        return target_directory(feature, target);
    }
    root_directory(feature).unwrap_or_else(|| feature.directory.clone())
}

pub fn step_workspace_id(feature_id: &str, step_id: &str) -> String {
    format!("feature:{feature_id}:{step_id}")
}

pub fn step_scope_key(step: &FeatureStep) -> String {
    format!("feature-step:{}", step.id)
}

pub fn step_session_title(feature: &Feature, step: &FeatureStep) -> String {
    step_label(feature, step)
}

fn matches(label: &str, hints: &[&str]) -> bool {
    let normalized = label.to_lowercase();
    hints.iter().any(|hint| normalized.contains(hint))
}

/// Perfil del paso: antes de crear la sesión manda la elección explícita,
/// luego el perfil guardado en el paso, el que se llama como el rol, el perfil
/// por defecto de la app y, por último, el primero. Una sesión ya creada
/// conserva el perfil del paso.
pub fn resolve_step_profile(
    step: &FeatureStep,
    profiles: &[StepProfileRef],
    default_profile_id: Option<&str>,
    override_id: Option<&str>,
) -> Option<String> {
    let exists = |id: Option<&str>| {
        id.filter(|value| !value.is_empty())
            .is_some_and(|value| profiles.iter().any(|profile| profile.id == value))
    };
    let has_session = step
        .session_id
        .as_deref()
        .is_some_and(|value| !value.is_empty());
    // La elección de la sesión manda antes de crearla; después manda el binding
    // que quedó guardado en el paso.
    if !has_session && exists(override_id) {
        return override_id.map(str::to_string);
    }
    if exists(step.profile_id.as_deref()) {
        return step.profile_id.clone();
    }
    if exists(override_id) {
        return override_id.map(str::to_string);
    }
    let role = step_role(&step.step_type)?;
    let named = profiles.iter().find(|profile| {
        matches(&format!("{} {}", profile.id, profile.name), role.profile_hints)
    });
    if let Some(profile) = named {
        return Some(profile.id.clone());
    }
    if exists(default_profile_id) {
        return default_profile_id.map(str::to_string);
    }
    profiles.first().map(|profile| profile.id.clone())
}

/// Agente del paso dentro del perfil resuelto. Si no hay coincidencia se deja
/// `None` para que use el agente por defecto del servidor.
pub fn resolve_step_agent(
    step: &FeatureStep,
    profile: Option<&ProfileManifest>,
) -> Option<String> {
    let Some(profile) = profile else {
        return step.agent_id.clone();
    };
    let exists = |id: Option<&str>| {
        id.filter(|value| !value.is_empty())
            .is_some_and(|value| profile.agents.iter().any(|agent| agent == value))
    };
    if exists(step.agent_id.as_deref()) {
        return step.agent_id.clone();
    }
    let role = step_role(&step.step_type)?;
    profile
        .agents
        .iter()
        .find(|agent| matches(agent, role.agent_hints))
        .cloned()
}

fn artifact_for(step_type: &str, feature: &Feature, step: &FeatureStep) -> Option<String> {
    let prefix = match step_type {
        "recon" => "RECON",
        "plan" => "PLAN",
        "verify" => "VERIFY",
        _ => return None,
    };
    let mut parts = vec![prefix.to_string()];
    let target = step_target(feature, step);
    // Con varios targets, el scope `.` de cada uno no puede compartir artefacto.
    if let Some(target) = target
        && feature.targets.len() > 1
    {
        let slug = slugify(&target.name);
        let fallback = slugify(&target.id);
        parts.push(if !slug.is_empty() {
            slug
        } else if !fallback.is_empty() {
            fallback
        } else {
            "repo".into()
        });
    }
    let scope = step_scope_path(feature, step);
    if scope != "." {
        let slug = slugify(&scope);
        parts.push(if slug.is_empty() { "scope".into() } else { slug });
    }
    Some(format!("{}.md", parts.join("-")))
}

/// `RECON-front.md`, `PLAN.md`, `VERIFY-api.md`…
pub fn step_artifact_name(feature: &Feature, step: &FeatureStep) -> Option<String> {
    artifact_for(&step.step_type, feature, step)
}

fn target_name(feature: &Feature, step: &FeatureStep) -> String {
    step_target(feature, step)
        .map(|target| target.name.clone())
        .or_else(|| feature.root.as_ref().map(|root| root.name.clone()))
        .unwrap_or_else(|| "feature".into())
}

fn reads_for(feature: &Feature, step: &FeatureStep) -> Vec<String> {
    let mut lines = vec![format!("- {}/BRIEF.md", feature.directory)];
    if feature.flow == "standard" {
        lines.push(format!("- {}/DECOMPOSITION.md", feature.directory));
    }
    if step.step_type == "plan"
        && let Some(recon) = artifact_for("recon", feature, step)
    {
        lines.push(format!("- {}/{recon}", feature.directory));
    }
    if (step.step_type == "implement" || step.step_type == "verify")
        && let Some(plan) = artifact_for("plan", feature, step)
    {
        lines.push(format!("- {}/{plan}", feature.directory));
    }
    if step.step_type == "integrate" {
        lines.push(format!(
            "- Los VERIFY-*.md de cada target y scope en {}",
            feature.directory
        ));
    }
    lines
}

fn writes_for(feature: &Feature, step: &FeatureStep) -> Vec<String> {
    let directory = &feature.directory;
    let artifact = step_artifact_name(feature, step);
    match step.step_type.as_str() {
        "recon" => vec![format!(
            "- {directory}/{} (rutas, restricciones y dudas; no edites código)",
            artifact.unwrap_or_default()
        )],
        "plan" => vec![format!(
            "- {directory}/{} (decisión, pasos y criterios de aceptación; no edites código)",
            artifact.unwrap_or_default()
        )],
        "implement" => vec![
            format!(
                "- Cambios de código solo en el scope `{}` del worktree {}",
                step_scope_path(feature, step),
                step_directory(feature, step)
            ),
            "- La verificación y el commit son otros pasos: no hagas commit ni push".into(),
        ],
        "verify" => vec![format!(
            "- {directory}/{} (resultado de tests, diff revisado y riesgos; no edites código)",
            artifact.unwrap_or_default()
        )],
        "integrate" => vec![
            "- Rebase sobre la base remota, commit, push y PR cuando el usuario lo pida".into(),
            "- Sin lógica de negocio ni cambios de código".into(),
        ],
        _ => Vec::new(),
    }
}

/// Encargo de la sesión de un paso. `None` para `coordinate`: su conversación
/// sigue abriéndose desde el panel del coordinador con `coordinatorPrompt`.
pub fn step_prompt(
    feature: &Feature,
    step: &FeatureStep,
    context: &StepLaunchContext<'_>,
) -> Option<String> {
    if step.step_type == "coordinate" {
        return None;
    }
    let role = step_role(&step.step_type)?;
    let scope = step_scope_path(feature, step);
    let mut lines = vec![
        format!(
            "Eres el {} de la feature «{}» ({}).",
            role.label, feature.name, feature.id
        ),
        String::new(),
        "No creas sesiones ni cambias el grafo de pasos: la app ejecuta y el usuario revisa."
            .into(),
        String::new(),
        "## Feature".into(),
        if feature.brief.trim().is_empty() {
            "(sin brief)".into()
        } else {
            feature.brief.trim().to_string()
        },
    ];

    if let Some(issue) = &feature.issue {
        lines.push(String::new());
        let mut issue_line = format!("Issue: #{} - {}", issue.number, issue.title);
        if let Some(url) = issue.url.as_deref().filter(|url| !url.is_empty()) {
            issue_line.push('\n');
            issue_line.push_str(url);
        }
        lines.push(issue_line);
    }

    let profile_label = context
        .profile
        .map(|profile| profile.name.as_str())
        .unwrap_or("(sin perfil)");
    let agent_label = context.agent_id.unwrap_or("(por defecto)");
    let model_label = context.model.unwrap_or("(por defecto)");
    lines.push(String::new());
    lines.push("## Paso".into());
    lines.push(format!(
        "- Tipo: {} ({})",
        step.step_type, role.label
    ));
    lines.push(format!("- Repo: {}", target_name(feature, step)));
    lines.push(format!("- Scope: {scope}"));
    lines.push(format!("- Worktree: {}", context.directory));
    lines.push(format!(
        "- Perfil: {profile_label} · agente: {agent_label} · modelo: {model_label}"
    ));

    if let Some(profile) = context.profile {
        let mut available = Vec::new();
        if !profile.skills.is_empty() {
            available.push(format!("skills [{}]", profile.skills.join(", ")));
        }
        if !profile.mcps.is_empty() {
            available.push(format!("MCPs [{}]", profile.mcps.join(", ")));
        }
        if !profile.plugins.is_empty() {
            available.push(format!("plugins [{}]", profile.plugins.join(", ")));
        }
        if !available.is_empty() {
            lines.push(format!("- Disponible: {}", available.join(", ")));
        }
    }

    lines.push(String::new());
    lines.push("## Lee".into());
    lines.extend(reads_for(feature, step));
    lines.push(String::new());
    lines.push("## Escribe".into());
    lines.extend(writes_for(feature, step));

    if feature.flow == "fast" && step.step_type == "implement" {
        lines.push(String::new());
        lines.push(
            "Flujo rápido: no hay coordinador ni plan. Trabaja con el brief y el alcance de arriba,"
                .into(),
        );
        lines.push(
            "sin inventar un plan separado; la verificación es el paso siguiente.".into(),
        );
    }

    lines.push(String::new());
    lines.push("## Reglas".into());
    lines.push("- No edites fuera del scope indicado.".into());
    lines.push("- No hagas commit ni push salvo en el paso de integración.".into());
    lines.push(
        "- Deja el resultado en el artefacto indicado; el usuario lo revisará antes de avanzar."
            .into(),
    );
    Some(lines.join("\n"))
}

/// Solo se lanza un paso pendiente cuyas dependencias ya están `done`.
pub fn can_launch_step<'a>(
    feature: &'a Feature,
    step_id: &str,
) -> Result<&'a FeatureStep, String> {
    if feature.status == "draft" {
        return Err("Confirma y prepara la feature antes de lanzar pasos.".into());
    }
    if matches!(feature.status.as_str(), "done" | "failed" | "cancelled") {
        return Err(format!(
            "La feature está '{}': no se lanzan pasos.",
            feature.status
        ));
    }
    let step = feature
        .steps
        .iter()
        .find(|item| item.id == step_id)
        .ok_or_else(|| format!("El paso '{step_id}' no existe."))?;
    // Reabrir una sesión ya creada es válido aunque el paso esté en revisión.
    if step
        .session_id
        .as_deref()
        .is_some_and(|value| !value.is_empty())
    {
        return Ok(step);
    }
    if step.status != "pending" {
        return Err("Solo se lanzan pasos pendientes.".into());
    }
    if !ready_steps(feature)
        .iter()
        .any(|item| item.id == step.id)
    {
        return Err("El paso aún tiene dependencias pendientes o un gate sin aprobar.".into());
    }
    if step.step_type == "coordinate" {
        return Err("La coordinación se abre desde el panel del coordinador.".into());
    }
    Ok(step)
}

fn all_counted_steps_done(feature: &Feature) -> bool {
    let counted: Vec<&FeatureStep> = feature
        .steps
        .iter()
        .filter(|step| step.status != "skipped")
        .collect();
    !counted.is_empty() && counted.iter().all(|step| step.status == "done")
}

/// Cierra un paso. `awaiting-review` es el gate; `done` libera a sus
/// dependientes. Al aprobar el último paso, la feature queda `done`.
pub fn advance_step(
    feature: Feature,
    step_id: &str,
    to: &str,
    now: u64,
) -> Result<Feature, String> {
    let moved = transition_step(feature, step_id, to, now)?;
    if to != "done" || !all_counted_steps_done(&moved) {
        return Ok(moved);
    }
    Ok(Feature {
        status: "done".into(),
        updated_at: now,
        ..moved
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::features::model::{FeatureTargetInput, transition_step};
    use crate::core::domain::features::test_support::{
        make_feature, make_profile, make_started_feature, make_started_feature_with,
    };
    use crate::core::model::IssueRef;

    fn step_of<'a>(feature: &'a Feature, kind: &str) -> &'a FeatureStep {
        feature
            .steps
            .iter()
            .find(|step| step.step_type == kind)
            .unwrap_or_else(|| panic!("falta el paso {kind}"))
    }

    fn move_step(feature: Feature, kind: &str, to: &str) -> Feature {
        let id = step_of(&feature, kind).id.clone();
        transition_step(feature, &id, to, 3000).unwrap()
    }

    fn profile_with(configure: impl FnOnce(&mut ProfileManifest)) -> ProfileManifest {
        let mut profile = make_profile();
        configure(&mut profile);
        profile
    }

    fn root_feature() -> Feature {
        make_started_feature_with(
            |input| {
                input.root = Some(crate::core::domain::features::model::FeatureRootInput {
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
            2000,
        )
    }

    #[test]
    fn step_directory_uses_root_and_target_worktrees() {
        let feature = root_feature();
        assert_eq!(
            step_directory(&feature, step_of(&feature, "coordinate")),
            "/data/features/feat-1/main"
        );
        assert_eq!(
            step_directory(&feature, step_of(&feature, "recon")),
            "/data/features/feat-1/main/repos/front"
        );

        let feature = make_started_feature();
        assert_eq!(
            step_directory(&feature, step_of(&feature, "coordinate")),
            "/data/features/feat-1"
        );
        assert_eq!(
            step_directory(&feature, step_of(&feature, "implement")),
            "/data/features/feat-1/web"
        );
    }

    #[test]
    fn step_helpers_build_workspace_scope_and_title() {
        let feature = root_feature();
        let recon = step_of(&feature, "recon");
        assert_eq!(step_workspace_id("f", "s"), "feature:f:s");
        assert_eq!(step_scope_key(recon), format!("feature-step:{}", recon.id));
        assert_eq!(step_session_title(&feature, recon), "Investigación · Front · front");
        assert_eq!(step_scope_path(&feature, recon), "front");
        assert_eq!(
            step_scope_path(&feature, step_of(&feature, "coordinate")),
            "."
        );
        assert!(step_target(&feature, step_of(&feature, "coordinate")).is_none());
    }

    #[test]
    fn resolve_step_profile_precedence() {
        let implement = step_of(&make_started_feature_with(|input| input.kind = "chore".into(), 2000), "implement").clone();
        let profiles = vec![
            StepProfileRef {
                id: "implementador".into(),
                name: "Implementador".into(),
            },
            StepProfileRef {
                id: "otro".into(),
                name: "Otro".into(),
            },
        ];

        let with_session = FeatureStep {
            profile_id: Some("implementador".into()),
            session_id: Some("ses-1".into()),
            ..implement.clone()
        };
        assert_eq!(
            resolve_step_profile(&with_session, &profiles, None, Some("otro")),
            Some("implementador".into())
        );

        let bound = FeatureStep {
            profile_id: Some("implementador".into()),
            ..implement.clone()
        };
        assert_eq!(
            resolve_step_profile(&bound, &profiles, None, Some("otro")),
            Some("otro".into())
        );

        let profiles_base = vec![
            StepProfileRef {
                id: "base".into(),
                name: "Base".into(),
            },
            StepProfileRef {
                id: "implementador".into(),
                name: "Implementador".into(),
            },
        ];
        assert_eq!(
            resolve_step_profile(&implement, &profiles_base, Some("base"), None),
            Some("implementador".into())
        );
        let only_base = [StepProfileRef {
            id: "base".into(),
            name: "Base".into(),
        }];
        assert_eq!(
            resolve_step_profile(&implement, &only_base, Some("base"), None),
            Some("base".into())
        );
        let only_solo = [StepProfileRef {
            id: "solo".into(),
            name: "Solo".into(),
        }];
        assert_eq!(
            resolve_step_profile(&implement, &only_solo, None, None),
            Some("solo".into())
        );
        assert_eq!(resolve_step_profile(&implement, &[], None, None), None);
    }

    #[test]
    fn resolve_step_agent_respects_step_and_role_hints() {
        let implement = step_of(&make_started_feature_with(|input| input.kind = "chore".into(), 2000), "implement").clone();
        let manifest = profile_with(|profile| {
            profile.agents = vec!["reviewer".into(), "implementer".into()];
        });
        let explicit = FeatureStep {
            agent_id: Some("reviewer".into()),
            ..implement.clone()
        };
        assert_eq!(
            resolve_step_agent(&explicit, Some(&manifest)).as_deref(),
            Some("reviewer")
        );
        assert_eq!(
            resolve_step_agent(&implement, Some(&manifest)).as_deref(),
            Some("implementer")
        );
        let empty = profile_with(|profile| profile.agents.clear());
        assert_eq!(resolve_step_agent(&implement, Some(&empty)), None);
        assert_eq!(resolve_step_agent(&explicit, None).as_deref(), Some("reviewer"));
    }

    #[test]
    fn artifacts_and_prompts_reference_scope_and_plan() {
        let feature = root_feature();
        let recon = step_of(&feature, "recon");
        let plan = step_of(&feature, "plan");
        let implement = step_of(&feature, "implement");
        let verify = step_of(&feature, "verify");
        let integrate = step_of(&feature, "integrate");

        assert_eq!(
            step_artifact_name(&feature, recon).as_deref(),
            Some("RECON-front.md")
        );
        assert_eq!(
            step_artifact_name(&feature, plan).as_deref(),
            Some("PLAN-front.md")
        );
        assert_eq!(
            step_artifact_name(&feature, verify).as_deref(),
            Some("VERIFY-front.md")
        );
        assert_eq!(step_artifact_name(&feature, implement), None);

        let multi = make_started_feature_with(
            |input| {
                input.targets = vec![
                    FeatureTargetInput {
                        repo_id: None,
                        name: "Front".into(),
                        repo_path: "/repos/front".into(),
                        ..Default::default()
                    },
                    FeatureTargetInput {
                        repo_id: None,
                        name: "Back".into(),
                        repo_path: "/repos/back".into(),
                        ..Default::default()
                    },
                ];
            },
            2000,
        );
        let front_recon = multi
            .steps
            .iter()
            .find(|step| {
                step.step_type == "recon" && step.target_id.as_deref() == Some("target-front")
            })
            .unwrap();
        let back_recon = multi
            .steps
            .iter()
            .find(|step| {
                step.step_type == "recon" && step.target_id.as_deref() == Some("target-back")
            })
            .unwrap();
        assert_eq!(
            step_artifact_name(&multi, front_recon).as_deref(),
            Some("RECON-front.md")
        );
        assert_eq!(
            step_artifact_name(&multi, back_recon).as_deref(),
            Some("RECON-back.md")
        );

        let manifest = make_profile();
        let context = StepLaunchContext {
            profile: Some(&manifest),
            agent_id: Some("implementer"),
            model: Some("provider/model"),
            directory: "/data/features/feat-1/main/repos/front",
        };
        let recon_prompt = step_prompt(&feature, recon, &context).unwrap();
        assert!(recon_prompt.contains("RECON-front.md"));
        let plan_prompt = step_prompt(&feature, plan, &context).unwrap();
        assert!(plan_prompt.contains("RECON-front.md"));
        let implement_prompt = step_prompt(&feature, implement, &context).unwrap();
        assert!(implement_prompt.contains("Cambios de código solo en el scope `front`"));
        assert!(implement_prompt.contains("no hagas commit ni push"));
        let verify_prompt = step_prompt(&feature, verify, &context).unwrap();
        assert!(verify_prompt.contains("VERIFY-front.md"));
        let integrate_prompt = step_prompt(&feature, integrate, &context).unwrap();
        assert!(integrate_prompt.contains("Rebase sobre la base remota"));
        assert!(
            step_prompt(&feature, step_of(&feature, "coordinate"), &context).is_none()
        );
    }

    #[test]
    fn prompt_includes_issue_and_profile_resources() {
        let feature = make_started_feature_with(
            |input| {
                input.issue = Some(IssueRef {
                    number: 12,
                    title: "Cobro roto".into(),
                    url: Some("https://github.com/acme/app/issues/12".into()),
                    body: None,
                });
            },
            2000,
        );
        let refer = feature
            .steps
            .iter()
            .find(|step| step.step_type == "plan")
            .unwrap();
        let manifest = profile_with(|profile| {
            profile.skills = vec!["s1".into(), "s2".into()];
            profile.mcps = vec!["m1".into()];
            profile.plugins = vec!["p1".into()];
        });
        let context = StepLaunchContext {
            profile: Some(&manifest),
            agent_id: None,
            model: None,
            directory: "/data/features/feat-1/web",
        };
        let prompt = step_prompt(&feature, refer, &context).unwrap();
        assert!(prompt.contains("Issue: #12 - Cobro roto\nhttps://github.com/acme/app/issues/12"));
        assert!(prompt.contains("- Disponible: skills [s1, s2], MCPs [m1], plugins [p1]"));
        assert!(prompt.contains("agente: (por defecto)"));
        assert!(prompt.contains("modelo: (por defecto)"));
        assert!(prompt.contains("Perfil: Implementador"));
    }

    #[test]
    fn fast_prompt_does_not_invent_a_plan() {
        let feature = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let prompt = step_prompt(
            &feature,
            step_of(&feature, "implement"),
            &StepLaunchContext {
                profile: None,
                agent_id: None,
                model: None,
                directory: "/data/features/feat-1/web",
            },
        )
        .unwrap();
        assert!(prompt.contains("Flujo rápido"));
        assert!(prompt.contains("no hay coordinador ni plan"));
        assert!(prompt.contains("(sin perfil)"));
    }

    #[test]
    fn can_launch_only_ready_steps_and_coordination_has_its_panel() {
        let mut feature = make_started_feature();
        assert_eq!(
            can_launch_step(&feature, &step_of(&feature, "coordinate").id).unwrap_err(),
            "La coordinación se abre desde el panel del coordinador."
        );
        assert_eq!(
            can_launch_step(&feature, &step_of(&feature, "recon").id).unwrap_err(),
            "El paso aún tiene dependencias pendientes o un gate sin aprobar."
        );

        feature = move_step(feature, "coordinate", "done");
        assert!(can_launch_step(&feature, &step_of(&feature, "recon").id).is_ok());

        feature = move_step(feature, "recon", "running");
        feature = move_step(feature, "recon", "awaiting-review");
        assert_eq!(
            can_launch_step(&feature, &step_of(&feature, "plan").id).unwrap_err(),
            "El paso aún tiene dependencias pendientes o un gate sin aprobar."
        );
        feature = move_step(feature, "recon", "done");
        assert!(can_launch_step(&feature, &step_of(&feature, "plan").id).is_ok());
    }

    #[test]
    fn can_launch_rejects_draft_closed_non_pending_and_missing_steps() {
        let draft = make_feature();
        assert_eq!(
            can_launch_step(&draft, "x").unwrap_err(),
            "Confirma y prepara la feature antes de lanzar pasos."
        );
        for status in ["done", "failed", "cancelled"] {
            let mut closed = make_started_feature();
            closed.status = status.into();
            assert_eq!(
                can_launch_step(&closed, "x").unwrap_err(),
                format!("La feature está '{status}': no se lanzan pasos.")
            );
        }
        let mut feature = make_started_feature();
        assert_eq!(
            can_launch_step(&feature, "no-existe").unwrap_err(),
            "El paso 'no-existe' no existe."
        );
        feature = move_step(feature, "coordinate", "done");
        feature = move_step(feature, "recon", "running");
        assert_eq!(
            can_launch_step(&feature, &step_of(&feature, "recon").id).unwrap_err(),
            "Solo se lanzan pasos pendientes."
        );
    }

    #[test]
    fn can_launch_reopens_existing_session_even_when_not_pending() {
        let mut feature = make_started_feature();
        let recon_id = step_of(&feature, "recon").id.clone();
        for step in &mut feature.steps {
            if step.id == recon_id {
                step.status = "awaiting-review".into();
                step.session_id = Some("ses-old".into());
            }
        }
        let step = can_launch_step(&feature, &recon_id).unwrap();
        assert_eq!(step.session_id.as_deref(), Some("ses-old"));
    }

    #[test]
    fn plan_under_review_blocks_implementation_until_approved() {
        let mut feature = make_started_feature();
        feature = move_step(feature, "coordinate", "done");
        feature = move_step(feature, "recon", "done");
        feature = move_step(feature, "plan", "running");

        let plan_id = step_of(&feature, "plan").id.clone();
        let implement_id = step_of(&feature, "implement").id.clone();
        let finished = advance_step(feature, &plan_id, "awaiting-review", 4000).unwrap();
        assert_eq!(
            can_launch_step(&finished, &implement_id).unwrap_err(),
            "El paso aún tiene dependencias pendientes o un gate sin aprobar."
        );
        let approved = advance_step(finished, &plan_id, "done", 5000).unwrap();
        assert!(can_launch_step(&approved, &implement_id).is_ok());
    }

    #[test]
    fn approving_last_step_closes_feature() {
        let feature = make_started_feature();
        let integrate_id = step_of(&feature, "integrate").id.clone();
        let steps = feature
            .steps
            .iter()
            .map(|step| {
                let mut step = step.clone();
                step.status = if step.step_type == "integrate" {
                    "awaiting-review".into()
                } else {
                    "done".into()
                };
                step
            })
            .collect();
        let result = advance_step(
            Feature { steps, ..feature },
            &integrate_id,
            "done",
            6000,
        )
        .unwrap();
        assert_eq!(result.status, "done");
        assert_eq!(result.updated_at, 6000);
    }

    #[test]
    fn advance_rejects_invalid_transition() {
        let feature = make_started_feature_with(|input| input.kind = "chore".into(), 2000);
        let implement_id = step_of(&feature, "implement").id.clone();
        assert_eq!(
            advance_step(feature, &implement_id, "awaiting-review", 3000).unwrap_err(),
            "No se puede pasar de 'pending' a 'awaiting-review'."
        );
    }
}
