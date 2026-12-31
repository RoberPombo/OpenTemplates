use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::core::model::{
    AppSettings, ProfileManifest, ProfileStore, RepoStore, SubprofileStore, WorkspaceStore,
};

pub const STORE_VERSION: u32 = 2;

pub const WORKSPACES_FILE: &str = "workspaces.json";
pub const REPOS_FILE: &str = "repos.json";
pub const PROFILES_FILE: &str = "profiles.json";
pub const SUBPROFILES_FILE: &str = "subprofiles.json";
pub const FEATURES_FILE: &str = "features.json";
pub const GOALS_FILE: &str = "goals.json";
const LEGACY_PROFILES_FILE: &str = "templates.json";
const LEGACY_PROFILES_DIR: &str = "templates";
pub const SETTINGS_FILE: &str = "settings.json";

fn now_stamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Escritura atómica con temporal en el mismo directorio.
pub fn write_json<T: Serialize>(dir: &Path, file: &str, value: &T) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("No se pudo crear {}: {e}", dir.display()))?;
    let raw = serde_json::to_string_pretty(value)
        .map_err(|e| format!("No se pudo serializar {file}: {e}"))?;
    let tmp = dir.join(format!(".{file}.tmp"));
    let path = dir.join(file);
    fs::write(&tmp, raw).map_err(|e| format!("No se pudo escribir {}: {e}", tmp.display()))?;
    fs::rename(&tmp, &path).map_err(|e| format!("No se pudo guardar {file}: {e}"))?;
    Ok(())
}

fn backup(path: &Path, suffix: &str) -> Option<PathBuf> {
    let name = path.file_name()?.to_string_lossy().to_string();
    let target = path.with_file_name(format!("{name}.{suffix}"));
    fs::rename(path, &target).ok()?;
    Some(target)
}

/// Carga `workspaces.json` y migra el store v1 al v2.
///
/// Si el fichero no se puede interpretar se aparta (`.broken-<ts>`) y se empieza
/// vacío: el store v1 no tenía datos que merezca la pena rescatar a mano.
pub fn load_workspaces(data_dir: &Path) -> (Vec<crate::core::model::Workspace>, Vec<String>) {
    let path = data_dir.join(WORKSPACES_FILE);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(_) => return (Vec::new(), Vec::new()),
    };
    let parsed: WorkspaceStore = match serde_json::from_str(&raw) {
        Ok(parsed) => parsed,
        Err(err) => {
            let backup = backup(&path, &format!("broken-{}", now_stamp()));
            let note = match backup {
                Some(backup) => format!(
                    "workspaces.json inválido ({err}); se apartó en {}",
                    backup.display()
                ),
                None => format!("workspaces.json inválido ({err}); se ignoró"),
            };
            return (Vec::new(), vec![note]);
        }
    };

    let mut warnings = Vec::new();
    if parsed.version < STORE_VERSION {
        if let Some(backup) = backup(&path, "v1.bak") {
            warnings.push(format!(
                "Store v1 detectado; copia en {}. Migrado a v{}.",
                backup.display(),
                STORE_VERSION
            ));
        } else {
            warnings.push(format!("Store v1 detectado; migrado a v{}.", STORE_VERSION));
        }
        let store = WorkspaceStore {
            version: STORE_VERSION,
            workspaces: parsed.workspaces.clone(),
        };
        if let Err(err) = write_json(data_dir, WORKSPACES_FILE, &store) {
            warnings.push(format!("No se pudo reescribir el store migrado: {err}"));
        }
    } else if parsed.version != STORE_VERSION {
        warnings.push(format!(
            "workspaces.json tiene versión {} (esperada {STORE_VERSION})",
            parsed.version
        ));
    }
    let mut workspaces = parsed.workspaces;
    if migrate_workspace_paths(data_dir, &mut workspaces) {
        let store = WorkspaceStore {
            version: STORE_VERSION,
            workspaces: workspaces.clone(),
        };
        if let Err(err) = write_json(data_dir, WORKSPACES_FILE, &store) {
            warnings.push(format!(
                "No se pudieron migrar las rutas de perfiles: {err}"
            ));
        }
    }
    (workspaces, warnings)
}

fn profile_prefixes(data_dir: &Path) -> (String, String) {
    (
        data_dir.join("templates").to_string_lossy().to_string(),
        data_dir.join("profiles").to_string_lossy().to_string(),
    )
}

fn rewrite_path(path: &str, legacy: &str, current: &str) -> String {
    if path == legacy {
        return current.to_string();
    }
    match path.strip_prefix(legacy) {
        Some(rest) if rest.starts_with('/') => format!("{current}{rest}"),
        _ => path.to_string(),
    }
}

fn migrate_workspace_paths(data_dir: &Path, workspaces: &mut [crate::core::model::Workspace]) -> bool {
    let (legacy, current) = profile_prefixes(data_dir);
    let mut changed = false;
    for workspace in workspaces {
        for asset in workspace
            .agents
            .iter_mut()
            .chain(workspace.commands.iter_mut())
            .chain(workspace.plugins.iter_mut())
        {
            let next = rewrite_path(&asset.path, &legacy, &current);
            if next != asset.path {
                asset.path = next;
                changed = true;
            }
        }
        for skill in &mut workspace.skills {
            let next = rewrite_path(&skill.path, &legacy, &current);
            if next != skill.path {
                skill.path = next;
                changed = true;
            }
        }
    }
    changed
}

fn migrate_lock_paths(data_dir: &Path) {
    let (legacy, current) = profile_prefixes(data_dir);
    let Ok(entries) = fs::read_dir(data_dir.join("workspaces")) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let legacy_lock = dir.join("template.lock.json");
        let current_lock = dir.join("profile.lock.json");
        if let Ok(raw) = fs::read_to_string(&legacy_lock) {
            let next = raw.replace(&legacy, &current);
            if fs::write(&current_lock, next).is_ok() {
                let _ = fs::remove_file(&legacy_lock);
            }
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&current_lock) {
            let next = raw.replace(&legacy, &current);
            if next != raw {
                let _ = fs::write(&current_lock, next);
            }
        }
    }
}

pub fn load_repos(data_dir: &Path) -> Vec<crate::core::model::Repo> {
    read_json::<RepoStore>(&data_dir.join(REPOS_FILE))
        .map(|store| store.repos)
        .unwrap_or_default()
}

pub fn load_subprofiles(data_dir: &Path) -> Vec<crate::core::model::Subprofile> {
    read_json::<SubprofileStore>(&data_dir.join(SUBPROFILES_FILE))
        .map(|store| store.subprofiles)
        .unwrap_or_default()
}

pub fn save_subprofiles(
    data_dir: &Path,
    subprofiles: &[crate::core::model::Subprofile],
) -> Result<(), String> {
    let store = SubprofileStore {
        version: STORE_VERSION,
        subprofiles: subprofiles.to_vec(),
    };
    write_json(data_dir, SUBPROFILES_FILE, &store)
}

/// Migra el perfil del repo a partir del perfil o la base de sus workspaces.
/// Es idempotente: solo rellena repos que no tengan perfil.
pub fn migrate_repo_profiles(
    data_dir: &Path,
    repos: &mut [crate::core::model::Repo],
    workspaces: &[crate::core::model::Workspace],
) -> bool {
    let mut changed = false;
    for repo in repos.iter_mut() {
        if repo.profile_id.is_some() {
            continue;
        }
        let from_workspace = workspaces
            .iter()
            .find(|workspace| workspace.repo_id.as_deref() == Some(repo.id.as_str()))
            .and_then(|workspace| {
                workspace.profile_id.clone().or_else(|| {
                    crate::core::profiles::read_lock(&data_dir.join("workspaces").join(&workspace.id))
                        .and_then(|lock| lock.profile_id)
                })
            });
        if from_workspace.is_some() {
            repo.profile_id = from_workspace;
            repo.updated_at = now_ms();
            changed = true;
        }
    }
    changed
}

/// Crea un subperfil vacío por cada target que aún no tenga uno. Los targets
/// antiguos quedan así migrados sin instrucciones, como pide el modelo nuevo.
pub fn migrate_target_subprofiles(
    features: &mut [crate::core::model::Feature],
    subprofiles: &mut Vec<crate::core::model::Subprofile>,
) -> bool {
    let mut changed = false;
    for feature in features.iter_mut() {
        for target in feature.targets.iter_mut() {
            if target.subprofile_id.is_some() {
                continue;
            }
            let id = format!(
                "sub-{}-{}",
                sanitize_id(&feature.id),
                sanitize_id(&target.id)
            );
            if !subprofiles.iter().any(|item| item.id == id) {
                let now = now_ms();
                subprofiles.push(crate::core::model::Subprofile {
                    id: id.clone(),
                    repo_id: target.repo_id.clone(),
                    name: format!("{} · {}", feature.name, target.name),
                    instructions: String::new(),
                    version: 1,
                    created_at: now,
                    updated_at: now,
                });
            }
            target.subprofile_id = Some(id);
            changed = true;
        }
    }
    changed
}

pub(crate) fn sanitize_id(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "target".into()
    } else {
        trimmed.chars().take(80).collect()
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Objetivos de sesión serializados, indexados por `workspace:sesión`.
pub fn load_goals(data_dir: &Path) -> HashMap<String, String> {
    read_json(&data_dir.join(GOALS_FILE)).unwrap_or_default()
}

pub fn save_goals(data_dir: &Path, goals: &HashMap<String, String>) -> Result<(), String> {
    write_json(data_dir, GOALS_FILE, goals)
}

pub fn load_profiles(data_dir: &Path) -> (Vec<ProfileManifest>, Vec<String>) {
    let current = data_dir.join(PROFILES_FILE);
    let legacy = data_dir.join(LEGACY_PROFILES_FILE);
    let migrated = !current.exists() && legacy.exists();
    let mut profiles = read_json::<ProfileStore>(&current)
        .or_else(|| read_json::<ProfileStore>(&legacy))
        .map(|store| store.profiles)
        .unwrap_or_default();
    let mut warnings = Vec::new();

    // Migra el directorio anterior la primera vez y conserva sus manifiestos.
    let mut root = data_dir.join("profiles");
    let legacy_root = data_dir.join(LEGACY_PROFILES_DIR);
    if !root.exists() && legacy_root.exists() {
        let _ = fs::rename(&legacy_root, &root);
    }
    if !root.exists() && legacy_root.exists() {
        root = legacy_root;
    }
    if let Ok(entries) = fs::read_dir(&root) {
        for entry in entries.flatten() {
            let profile_manifest = entry.path().join("profile.json");
            let manifest_path = if profile_manifest.exists() {
                profile_manifest
            } else {
                entry.path().join("template.json")
            };
            let Some(manifest) = read_json::<ProfileManifest>(&manifest_path) else {
                continue;
            };
            if !crate::core::profiles::is_safe_id(&manifest.id) {
                continue;
            }
            if profiles.iter().any(|item| item.id == manifest.id) {
                continue;
            }
            warnings.push(format!("Perfil '{}' recuperado desde disco", manifest.id));
            profiles.push(manifest);
        }
    }
    migrate_lock_paths(data_dir);
    profiles.sort_by_key(|a| a.name.to_lowercase());
    if migrated {
        let store = ProfileStore {
            version: STORE_VERSION,
            profiles: profiles.clone(),
        };
        let _ = write_json(data_dir, PROFILES_FILE, &store);
    }
    (profiles, warnings)
}

pub fn load_settings(data_dir: &Path) -> AppSettings {
    read_json::<AppSettings>(&data_dir.join(SETTINGS_FILE)).unwrap_or_else(|| {
        let settings = AppSettings::default();
        let _ = write_json(data_dir, SETTINGS_FILE, &settings);
        settings
    })
}

pub fn save_workspaces(
    data_dir: &Path,
    workspaces: &[crate::core::model::Workspace],
) -> Result<(), String> {
    let store = WorkspaceStore {
        version: STORE_VERSION,
        workspaces: workspaces.to_vec(),
    };
    write_json(data_dir, WORKSPACES_FILE, &store)
}

pub fn save_repos(data_dir: &Path, repos: &[crate::core::model::Repo]) -> Result<(), String> {
    let store = RepoStore {
        version: STORE_VERSION,
        repos: repos.to_vec(),
    };
    write_json(data_dir, REPOS_FILE, &store)
}

pub fn save_profiles(data_dir: &Path, profiles: &[ProfileManifest]) -> Result<(), String> {
    let store = ProfileStore {
        version: STORE_VERSION,
        profiles: profiles.to_vec(),
    };
    write_json(data_dir, PROFILES_FILE, &store)
}

pub fn save_settings(data_dir: &Path, settings: &AppSettings) -> Result<(), String> {
    write_json(data_dir, SETTINGS_FILE, settings)
}

pub fn load_features(data_dir: &Path) -> (Vec<crate::core::model::Feature>, Vec<String>) {
    let path = data_dir.join(FEATURES_FILE);
    if !path.exists() {
        return (Vec::new(), Vec::new());
    }
    match read_json::<crate::core::model::FeatureStore>(&path) {
        Some(store) => (store.features, Vec::new()),
        None => (
            Vec::new(),
            vec!["features.json inválido; se ignoró".to_string()],
        ),
    }
}

pub fn save_features(data_dir: &Path, features: &[crate::core::model::Feature]) -> Result<(), String> {
    let store = crate::core::model::FeatureStore {
        version: 1,
        features: features.to_vec(),
    };
    write_json(data_dir, FEATURES_FILE, &store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::WorkspaceMode;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-store-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn migrates_a_v1_workspace_store() {
        let dir = temp_dir("migrate");
        let v1 = serde_json::json!({
            "version": 1,
            "workspaces": [{
                "id": "abc",
                "name": "programar",
                "projectPath": "/tmp/project",
                "mcpNames": ["alpha"],
                "skills": [],
                "model": null,
                "createdAt": 1,
                "updatedAt": 2
            }]
        });
        fs::write(
            dir.join(WORKSPACES_FILE),
            serde_json::to_string_pretty(&v1).unwrap(),
        )
        .unwrap();

        let (workspaces, warnings) = load_workspaces(&dir);

        assert_eq!(workspaces.len(), 1);
        assert_eq!(workspaces[0].name, "programar");
        assert_eq!(workspaces[0].mcp_names, vec!["alpha".to_string()]);
        assert_eq!(workspaces[0].mode, WorkspaceMode::Adhoc);
        assert!(!warnings.is_empty());
        assert!(dir.join("workspaces.json.v1.bak").is_file());

        let migrated: WorkspaceStore =
            read_json(&dir.join(WORKSPACES_FILE)).expect("store migrado");
        assert_eq!(migrated.version, STORE_VERSION);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn backs_up_a_broken_store_instead_of_failing() {
        let dir = temp_dir("broken");
        fs::write(dir.join(WORKSPACES_FILE), "{not json").unwrap();

        let (workspaces, warnings) = load_workspaces(&dir);

        assert!(workspaces.is_empty());
        assert_eq!(warnings.len(), 1);
        let backups = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().contains(".broken-"))
            .count();
        assert_eq!(backups, 1);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn imports_profile_manifests_from_disk() {
        let dir = temp_dir("profiles");
        let tpl = dir.join("profiles").join("backend");
        fs::create_dir_all(&tpl).unwrap();
        fs::write(
            tpl.join("template.json"),
            serde_json::json!({ "id": "backend", "name": "Backend" }).to_string(),
        )
        .unwrap();

        let (profiles, warnings) = load_profiles(&dir);

        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].version, 1);
        assert_eq!(warnings.len(), 1);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rewrites_profile_paths_in_workspaces_and_locks() {
        let dir = temp_dir("paths");
        let mut workspace = crate::core::model::Workspace {
            id: "w1".into(),
            name: "w1".into(),
            project_path: "/tmp/project".into(),
            ..crate::core::model::Workspace::default()
        };
        workspace.agents = vec![crate::core::model::AssetRef {
            id: "reviewer".into(),
            path: dir
                .join("templates/backend/agents/reviewer.md")
                .to_string_lossy()
                .to_string(),
            source: "template".into(),
        }];
        save_workspaces(&dir, std::slice::from_ref(&workspace)).unwrap();
        let workspace_dir = dir.join("workspaces/w1");
        fs::create_dir_all(&workspace_dir).unwrap();
        fs::write(
            workspace_dir.join("template.lock.json"),
            serde_json::json!({
                "templateId": "backend",
                "agents": [{
                    "id": "reviewer",
                    "path": dir.join("templates/backend/agents/reviewer.md").to_string_lossy(),
                    "source": "template"
                }]
            })
            .to_string(),
        )
        .unwrap();
        fs::write(
            dir.join(PROFILES_FILE),
            serde_json::json!({ "version": STORE_VERSION, "profiles": [] }).to_string(),
        )
        .unwrap();

        let (workspaces, _) = load_workspaces(&dir);
        let _ = load_profiles(&dir);

        assert_eq!(
            workspaces[0].agents[0].path,
            dir.join("profiles/backend/agents/reviewer.md")
                .to_string_lossy()
        );
        let lock = fs::read_to_string(workspace_dir.join("profile.lock.json")).unwrap();
        assert!(lock.contains("profiles/backend"));
        assert!(!workspace_dir.join("template.lock.json").exists());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn migrates_the_legacy_templates_file_to_profiles() {
        let dir = temp_dir("legacy-profiles");
        fs::write(
            dir.join(LEGACY_PROFILES_FILE),
            serde_json::json!({
                "version": STORE_VERSION,
                "templates": [{ "id": "backend", "name": "Backend" }]
            })
            .to_string(),
        )
        .unwrap();

        let (profiles, _) = load_profiles(&dir);

        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].id, "backend");
        assert!(dir.join(PROFILES_FILE).exists());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn guarda_y_carga_objetivos_por_clave() {
        let dir = temp_dir("goals");
        let mut goals = HashMap::new();
        goals.insert("w1:s1".to_string(), "{\"text\":\"uno\"}".to_string());
        save_goals(&dir, &goals).unwrap();
        assert_eq!(load_goals(&dir), goals);
        assert!(load_goals(&temp_dir("goals-vacio")).is_empty());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn migrates_repo_profile_from_workspace_or_lock() {
        let dir = temp_dir("repo-profile");
        let mut repos = vec![crate::core::model::Repo {
            id: "r1".into(),
            name: "Repo".into(),
            path: "/repo".into(),
            remote: None,
            provider: "none".into(),
            main_branch: "main".into(),
            profile_id: None,
            bootstrap: Vec::new(),
            created_at: 0,
            updated_at: 0,
        }];
        let workspaces = vec![crate::core::model::Workspace {
            id: "w1".into(),
            repo_id: Some("r1".into()),
            profile_id: Some("backend".into()),
            ..crate::core::model::Workspace::default()
        }];

        assert!(migrate_repo_profiles(&dir, &mut repos, &workspaces));
        assert_eq!(repos[0].profile_id.as_deref(), Some("backend"));
        assert!(!migrate_repo_profiles(&dir, &mut repos, &workspaces));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn creates_an_empty_subprofile_per_target() {
        let now = 1;
        let mut features = vec![crate::core::model::Feature {
            id: "feat-1".into(),
            name: "Demo".into(),
            kind: "feature".into(),
            flow: "standard".into(),
            status: "confirmed".into(),
            brief: "demo".into(),
            instructions: String::new(),
            global_instructions: String::new(),
            issue: None,
            directory: "/feature".into(),
            root: None,
            targets: vec![crate::core::model::FeatureTarget {
                id: "target-web".into(),
                repo_id: Some("r1".into()),
                subprofile_id: None,
                name: "Web".into(),
                repo_path: "/web".into(),
                base_branch: "main".into(),
                branch: "feature/demo".into(),
                relative_path: "web".into(),
                scopes: Vec::new(),
                bootstrap: Vec::new(),
                instructions: String::new(),
            }],
            steps: Vec::new(),
            created_at: now,
            updated_at: now,
        }];
        let mut subprofiles = Vec::new();

        assert!(migrate_target_subprofiles(&mut features, &mut subprofiles));
        assert_eq!(subprofiles.len(), 1);
        assert!(subprofiles[0].instructions.is_empty());
        assert_eq!(
            features[0].targets[0].subprofile_id.as_deref(),
            Some(subprofiles[0].id.as_str())
        );
        assert!(!migrate_target_subprofiles(&mut features, &mut subprofiles));
        fs::remove_dir_all(temp_dir("subprofiles")).ok();
    }
}
