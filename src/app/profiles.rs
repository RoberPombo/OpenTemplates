//! Perfiles, subperfiles y AGENTS.md desde la UI.
//!
//! Las operaciones son síncronas y devuelven el bootstrap refrescado para que
//! el puente actualice listas, selección y avisos en el hilo de UI.

use std::collections::BTreeMap;

use crate::core::commands::library;
use crate::core::commands::profiles as cmd;
use crate::core::model::{Bootstrap, ProfileManifest, Subprofile};
use crate::core::state::AppState;
use crate::{ProfileItem, SubprofileItem};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileForm {
    pub id: String,
    pub name: String,
    pub description: String,
    pub model: String,
    pub models: String,
}

impl ProfileForm {
    pub fn from_manifest(manifest: &ProfileManifest) -> Self {
        Self {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            description: manifest.description.clone(),
            model: manifest.model.clone().unwrap_or_default(),
            models: manifest.models.join(", "),
        }
    }

    pub fn apply_to(&self, mut manifest: ProfileManifest) -> ProfileManifest {
        manifest.id = self.id.trim().to_string();
        manifest.name = self.name.trim().to_string();
        manifest.description = self.description.trim().to_string();
        manifest.model = Some(self.model.trim().to_string()).filter(|model| !model.is_empty());
        manifest.models = self
            .models
            .split([',', '\n'])
            .map(str::trim)
            .filter(|model| !model.is_empty())
            .map(str::to_string)
            .collect();
        manifest
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubprofileForm {
    pub id: String,
    pub name: String,
    pub repo_id: String,
    pub instructions: String,
}

impl SubprofileForm {
    pub fn from_subprofile(subprofile: &Subprofile) -> Self {
        Self {
            id: subprofile.id.clone(),
            name: subprofile.name.clone(),
            repo_id: subprofile.repo_id.clone().unwrap_or_default(),
            instructions: subprofile.instructions.clone(),
        }
    }

    pub fn apply_to(&self, mut subprofile: Subprofile) -> Subprofile {
        subprofile.id = self.id.trim().to_string();
        subprofile.name = self.name.trim().to_string();
        subprofile.repo_id = Some(self.repo_id.trim().to_string()).filter(|id| !id.is_empty());
        subprofile.instructions = self.instructions.clone();
        subprofile
    }
}

#[derive(Debug)]
pub struct ProfileSaved {
    pub manifest: ProfileManifest,
    pub bootstrap: Bootstrap,
}

#[derive(Debug)]
pub struct SubprofileSaved {
    pub subprofile: Subprofile,
    pub bootstrap: Bootstrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsScope {
    Profile,
    Machine,
    Repo,
}

impl AgentsScope {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim() {
            "perfil" | "profile" => Ok(Self::Profile),
            "maquina" | "máquina" | "machine" => Ok(Self::Machine),
            "repo" => Ok(Self::Repo),
            other => Err(format!("Ámbito de AGENTS.md no válido: '{other}'")),
        }
    }
}

fn empty_manifest() -> ProfileManifest {
    ProfileManifest {
        id: String::new(),
        name: String::new(),
        description: String::new(),
        version: 1,
        agents: Vec::new(),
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
        created_at: 0,
        updated_at: 0,
    }
}

fn empty_subprofile() -> Subprofile {
    Subprofile {
        id: String::new(),
        repo_id: None,
        name: String::new(),
        instructions: String::new(),
        version: 1,
        created_at: 0,
        updated_at: 0,
    }
}

pub fn profile_item(manifest: &ProfileManifest) -> ProfileItem {
    let mut segments = vec![
        format!("id: {}", manifest.id),
        format!("v{}", manifest.version),
    ];
    let model = manifest
        .model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .unwrap_or("sin modelo");
    segments.push(model.to_string());
    ProfileItem {
        id: manifest.id.as_str().into(),
        name: manifest.name.as_str().into(),
        description: manifest.description.as_str().into(),
        model: manifest.model.as_deref().unwrap_or("").into(),
        models: manifest.models.join(", ").into(),
        detail: segments.join(" · ").into(),
    }
}

pub fn profile_items(profiles: &[ProfileManifest]) -> Vec<ProfileItem> {
    profiles.iter().map(profile_item).collect()
}

pub fn subprofile_item(subprofile: &Subprofile) -> SubprofileItem {
    let repo = subprofile
        .repo_id
        .as_deref()
        .map(str::trim)
        .filter(|repo| !repo.is_empty())
        .unwrap_or("global");
    SubprofileItem {
        id: subprofile.id.as_str().into(),
        name: subprofile.name.as_str().into(),
        repo: subprofile.repo_id.as_deref().unwrap_or("").into(),
        instructions: subprofile.instructions.as_str().into(),
        detail: format!("{repo} · v{}", subprofile.version).into(),
    }
}

pub fn subprofile_items(subprofiles: &[Subprofile]) -> Vec<SubprofileItem> {
    subprofiles.iter().map(subprofile_item).collect()
}

pub fn save_profile(state: &AppState, form: &ProfileForm) -> Result<ProfileSaved, String> {
    let id = form.id.trim();
    let existing = state
        .profiles
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|profile| profile.id == id)
        .cloned();
    let manifest = form.apply_to(existing.unwrap_or_else(empty_manifest));
    let manifest = cmd::save_profile(state, manifest)?;
    let bootstrap = library::bootstrap(state);
    Ok(ProfileSaved {
        manifest,
        bootstrap,
    })
}

pub fn duplicate_profile(
    state: &AppState,
    source_id: &str,
    form: &ProfileForm,
) -> Result<ProfileSaved, String> {
    let manifest = form.apply_to(empty_manifest());
    let manifest = cmd::duplicate_profile(state, source_id.trim().to_string(), manifest)?;
    let bootstrap = library::bootstrap(state);
    Ok(ProfileSaved {
        manifest,
        bootstrap,
    })
}

pub fn delete_profile(state: &AppState, id: &str) -> Result<Bootstrap, String> {
    cmd::delete_profile(state, id.trim().to_string())?;
    Ok(library::bootstrap(state))
}

pub fn save_subprofile(state: &AppState, form: &SubprofileForm) -> Result<SubprofileSaved, String> {
    let id = form.id.trim();
    let existing = state
        .subprofiles
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .find(|subprofile| subprofile.id == id)
        .cloned();
    let subprofile = form.apply_to(existing.unwrap_or_else(empty_subprofile));
    let subprofile = cmd::save_subprofile(state, subprofile)?;
    let bootstrap = library::bootstrap(state);
    Ok(SubprofileSaved {
        subprofile,
        bootstrap,
    })
}

pub fn delete_subprofile(state: &AppState, id: &str) -> Result<Bootstrap, String> {
    cmd::delete_subprofile(state, id.trim().to_string())?;
    Ok(library::bootstrap(state))
}

fn agents_target(target: &str, fallback: Option<&str>, kind: &str) -> Result<String, String> {
    let target = target.trim();
    if !target.is_empty() {
        return Ok(target.to_string());
    }
    fallback
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("Selecciona {kind}"))
}

pub fn load_agents(
    state: &AppState,
    scope: &str,
    target: &str,
    fallback: Option<&str>,
) -> Result<String, String> {
    match AgentsScope::parse(scope)? {
        AgentsScope::Machine => Ok(cmd::machine_agents_md()),
        AgentsScope::Profile => {
            let id = agents_target(target, fallback, "un perfil")?;
            Ok(cmd::profile_agents_md(state, id))
        }
        AgentsScope::Repo => {
            let id = agents_target(target, fallback, "un repositorio")?;
            Ok(cmd::repo_agents_md(state, id))
        }
    }
}

pub fn save_agents(
    state: &AppState,
    scope: &str,
    target: &str,
    fallback: Option<&str>,
    content: String,
) -> Result<(), String> {
    match AgentsScope::parse(scope)? {
        AgentsScope::Machine => cmd::save_machine_agents_md(content),
        AgentsScope::Profile => {
            let id = agents_target(target, fallback, "un perfil")?;
            cmd::save_profile_agents_md(state, id, content).map(|_| ())
        }
        AgentsScope::Repo => {
            let id = agents_target(target, fallback, "un repositorio")?;
            cmd::save_repo_agents_md(state, id, content)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{Feature, Repo};
    use serde_json::json;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-profiles-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn form(id: &str, name: &str) -> ProfileForm {
        ProfileForm {
            id: id.into(),
            name: name.into(),
            description: "perfil de prueba".into(),
            model: "openai/gpt".into(),
            models: "openai/gpt, anthropic/claude".into(),
        }
    }

    fn repo(id: &str, path: &str) -> Repo {
        Repo {
            id: id.into(),
            name: "proyecto".into(),
            path: path.into(),
            remote: None,
            provider: "none".into(),
            main_branch: "main".into(),
            profile_id: None,
            bootstrap: Vec::new(),
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn mapea_perfiles_y_subperfiles_a_items_de_ui() {
        let root = temp_dir("mapeo");
        let state = AppState::load(root.join("data"));

        let saved = save_profile(&state, &form("backend", "Backend")).unwrap();
        let item = profile_item(&saved.manifest);
        assert_eq!(item.id.as_str(), "backend");
        assert_eq!(item.name.as_str(), "Backend");
        assert_eq!(item.description.as_str(), "perfil de prueba");
        assert_eq!(item.model.as_str(), "openai/gpt");
        assert_eq!(item.models.as_str(), "openai/gpt, anthropic/claude");
        assert_eq!(item.detail.as_str(), "id: backend · v1 · openai/gpt");

        let saved_sub = save_subprofile(
            &state,
            &SubprofileForm {
                id: "front".into(),
                name: "Frontend".into(),
                repo_id: "r1".into(),
                instructions: "Solo UI".into(),
            },
        )
        .unwrap();
        let sub_item = subprofile_item(&saved_sub.subprofile);
        assert_eq!(sub_item.id.as_str(), "front");
        assert_eq!(sub_item.name.as_str(), "Frontend");
        assert_eq!(sub_item.repo.as_str(), "r1");
        assert_eq!(sub_item.instructions.as_str(), "Solo UI");
        assert_eq!(sub_item.detail.as_str(), "r1 · v1");
        assert_eq!(profile_items(&saved.bootstrap.profiles).len(), 1);
        assert_eq!(subprofile_items(&saved_sub.bootstrap.subprofiles).len(), 1);

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn crud_de_perfiles_persiste_valida_y_conserva_campos() {
        let root = temp_dir("perfiles");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());

        let created = save_profile(
            &state,
            &ProfileForm {
                description: "  desc  ".into(),
                model: "openai/gpt".into(),
                models: "openai/gpt, anthropic/claude, openai/gpt".into(),
                ..form(" backend ", " Backend ")
            },
        )
        .unwrap();
        assert_eq!(created.manifest.id, "backend");
        assert_eq!(created.manifest.name, "Backend");
        assert_eq!(created.manifest.description, "desc");
        assert_eq!(
            created.manifest.models,
            vec!["openai/gpt", "anthropic/claude"]
        );
        assert_eq!(created.manifest.model.as_deref(), Some("openai/gpt"));
        assert_eq!(created.manifest.version, 1);
        assert_eq!(created.bootstrap.profiles.len(), 1);

        // Los campos que el formulario no edita se conservan al guardar.
        let mut with_extra = created.manifest.clone();
        with_extra.agents = vec!["reviewer".into()];
        with_extra.skills = vec!["testing".into()];
        cmd::save_profile(&state, with_extra).unwrap();
        let edited = save_profile(
            &state,
            &ProfileForm {
                description: "otra".into(),
                ..form("backend", "Backend 2")
            },
        )
        .unwrap();
        assert_eq!(edited.manifest.name, "Backend 2");
        assert_eq!(edited.manifest.description, "otra");
        assert_eq!(edited.manifest.agents, vec!["reviewer"]);
        assert_eq!(edited.manifest.skills, vec!["testing"]);
        assert_eq!(edited.manifest.version, 3);

        save_agents(&state, "perfil", "backend", None, "reglas backend".into()).unwrap();
        let duplicate = duplicate_profile(
            &state,
            "backend",
            &ProfileForm {
                id: "backend-copia".into(),
                name: "Backend copia".into(),
                ..form("backend-copia", "Backend copia")
            },
        )
        .unwrap();
        assert_eq!(duplicate.manifest.id, "backend-copia");
        assert_eq!(duplicate.manifest.version, 1);
        assert_eq!(
            load_agents(&state, "perfil", "backend-copia", None).unwrap(),
            "reglas backend"
        );

        let same_id =
            duplicate_profile(&state, "backend", &form("backend", "Backend")).unwrap_err();
        assert!(same_id.contains("distinto"), "{same_id}");

        for invalid in [
            ProfileForm {
                id: "".into(),
                ..form("x", "X")
            },
            ProfileForm {
                id: "a/b".into(),
                ..form("x", "X")
            },
            ProfileForm {
                name: "   ".into(),
                ..form("nuevo", "   ")
            },
        ] {
            assert!(save_profile(&state, &invalid).is_err());
        }
        assert_eq!(state.profiles.lock().unwrap().len(), 2);

        drop(state);
        let reloaded = AppState::load(data_dir);
        assert_eq!(reloaded.profiles.lock().unwrap().len(), 2);
        assert_eq!(
            cmd::profile_agents_md(&reloaded, "backend-copia".into()),
            "reglas backend"
        );

        let bootstrap = delete_profile(&reloaded, "backend-copia").unwrap();
        assert_eq!(bootstrap.profiles.len(), 1);
        assert!(
            reloaded
                .profiles
                .lock()
                .unwrap()
                .iter()
                .all(|profile| profile.id != "backend-copia")
        );

        drop(reloaded);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn crud_de_subperfiles_persiste_valida_y_bloquea_si_esta_ligado() {
        let root = temp_dir("subperfiles");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());

        let created = save_subprofile(
            &state,
            &SubprofileForm {
                id: " front ".into(),
                name: " Frontend ".into(),
                repo_id: " r1 ".into(),
                instructions: "Solo UI".into(),
            },
        )
        .unwrap();
        assert_eq!(created.subprofile.id, "front");
        assert_eq!(created.subprofile.name, "Frontend");
        assert_eq!(created.subprofile.repo_id.as_deref(), Some("r1"));
        assert_eq!(created.subprofile.version, 1);
        assert_eq!(created.bootstrap.subprofiles.len(), 1);

        let edited = save_subprofile(
            &state,
            &SubprofileForm {
                id: "front".into(),
                name: "Frontend 2".into(),
                repo_id: "  ".into(),
                instructions: "Nueva guía".into(),
            },
        )
        .unwrap();
        assert_eq!(edited.subprofile.name, "Frontend 2");
        assert_eq!(edited.subprofile.repo_id, None);
        assert_eq!(edited.subprofile.instructions, "Nueva guía");
        assert_eq!(edited.subprofile.version, 2);

        for invalid in [
            SubprofileForm {
                id: "".into(),
                ..SubprofileForm::default()
            },
            SubprofileForm {
                id: "sp".into(),
                name: "  ".into(),
                ..SubprofileForm::default()
            },
            SubprofileForm {
                id: "../fuera".into(),
                name: "Fuera".into(),
                ..SubprofileForm::default()
            },
        ] {
            assert!(save_subprofile(&state, &invalid).is_err());
        }

        drop(state);
        let reloaded = AppState::load(data_dir);
        assert_eq!(reloaded.subprofiles.lock().unwrap().len(), 1);

        let feature: Feature = serde_json::from_value(json!({
            "id": "f1",
            "name": "Feature",
            "kind": "feature",
            "flow": "standard",
            "status": "draft",
            "directory": "/tmp/f1",
            "targets": [{
                "id": "t1",
                "subprofileId": "front",
                "name": "principal",
                "repoPath": "/tmp/repo",
                "baseBranch": "main",
                "branch": "feat",
                "relativePath": ""
            }],
            "createdAt": 0,
            "updatedAt": 0
        }))
        .unwrap();
        reloaded.features.lock().unwrap().push(feature);
        let blocked = delete_subprofile(&reloaded, "front").unwrap_err();
        assert!(blocked.contains("ligado"), "{blocked}");
        assert_eq!(reloaded.subprofiles.lock().unwrap().len(), 1);

        reloaded.features.lock().unwrap().clear();
        let bootstrap = delete_subprofile(&reloaded, "front").unwrap();
        assert!(bootstrap.subprofiles.is_empty());
        let missing = delete_subprofile(&reloaded, "front").unwrap_err();
        assert!(missing.contains("no existe"), "{missing}");

        drop(reloaded);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn edita_agents_de_perfil_y_repo_y_valida_ambito_y_objetivo() {
        let root = temp_dir("agents");
        let state = AppState::load(root.join("data"));
        save_profile(&state, &form("p1", "Perfil 1")).unwrap();

        save_agents(
            &state,
            "perfil",
            "",
            Some("p1"),
            "# Perfil\ninstrucciones".into(),
        )
        .unwrap();
        assert_eq!(
            load_agents(&state, "perfil", "p1", None).unwrap(),
            "# Perfil\ninstrucciones"
        );

        let repo_dir = root.join("repo");
        fs::create_dir_all(&repo_dir).unwrap();
        state
            .repos
            .lock()
            .unwrap()
            .push(repo("r1", &repo_dir.to_string_lossy()));
        save_agents(&state, "repo", "r1", None, "# Repo\ninstrucciones".into()).unwrap();
        assert_eq!(
            load_agents(&state, "repo", "", Some("r1")).unwrap(),
            "# Repo\ninstrucciones"
        );
        assert_eq!(
            fs::read_to_string(repo_dir.join("AGENTS.md")).unwrap(),
            "# Repo\ninstrucciones"
        );

        for scope in ["perfil", "repo"] {
            let error = load_agents(&state, scope, "  ", None).unwrap_err();
            assert!(error.contains("Selecciona"), "{scope}: {error}");
            let error = save_agents(&state, scope, "  ", None, "x".into()).unwrap_err();
            assert!(error.contains("Selecciona"), "{scope}: {error}");
        }
        let invalid = load_agents(&state, "otro", "p1", None).unwrap_err();
        assert!(invalid.contains("no válido"), "{invalid}");
        assert_eq!(AgentsScope::parse("maquina").unwrap(), AgentsScope::Machine);

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
