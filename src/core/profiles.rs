use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::core::library;
use crate::core::model::{AssetRef, Library, McpInfo, ProfileLock, ProfileManifest, SkillRef};

pub fn profiles_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("profiles")
}

/// Un id de perfil nunca puede salir de `profiles/`.
pub fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && !id.contains('/')
        && !id.contains('\\')
        && !id.contains("..")
}

pub fn profile_dir(root: &Path, id: &str) -> PathBuf {
    root.join(id)
}

pub fn manifest_path(root: &Path, id: &str) -> PathBuf {
    profile_dir(root, id).join("profile.json")
}

pub fn ensure_profile_dir(root: &Path, id: &str) -> Result<PathBuf, String> {
    if !is_safe_id(id) {
        return Err(format!("Identificador de perfil no válido: '{id}'"));
    }
    let dir = profile_dir(root, id);
    for child in ["", "agents", "commands", "skills", "plugins"] {
        let path = if child.is_empty() {
            dir.clone()
        } else {
            dir.join(child)
        };
        fs::create_dir_all(&path)
            .map_err(|e| format!("No se pudo crear {}: {e}", path.display()))?;
    }
    Ok(dir)
}

pub fn save_manifest(root: &Path, manifest: &ProfileManifest) -> Result<(), String> {
    ensure_profile_dir(root, &manifest.id)?;
    let path = manifest_path(root, &manifest.id);
    let raw = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("No se pudo serializar el perfil: {e}"))?;
    let tmp = path.with_file_name(".profile.json.tmp");
    fs::write(&tmp, raw).map_err(|e| format!("No se pudo escribir {}: {e}", tmp.display()))?;
    fs::rename(&tmp, &path).map_err(|e| format!("No se pudo guardar el perfil: {e}"))?;
    Ok(())
}

pub fn read_manifest(root: &Path, id: &str) -> Option<ProfileManifest> {
    let raw = fs::read_to_string(manifest_path(root, id))
        .or_else(|_| fs::read_to_string(profile_dir(root, id).join("template.json")))
        .ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn read_agents_md(root: &Path, id: &str) -> String {
    fs::read_to_string(profile_dir(root, id).join("AGENTS.md")).unwrap_or_default()
}

pub fn write_agents_md(root: &Path, id: &str, content: &str) -> Result<(), String> {
    let dir = ensure_profile_dir(root, id)?;
    let path = dir.join("AGENTS.md");
    fs::write(&path, content).map_err(|e| format!("No se pudo escribir {}: {e}", path.display()))
}

/// Capa global de la plantilla: se pinta después del AGENTS.md global del
/// usuario y solo en los worktrees que usan este perfil.
pub fn read_global_agents_md(root: &Path, id: &str) -> String {
    fs::read_to_string(profile_dir(root, id).join("GLOBAL.md")).unwrap_or_default()
}

pub fn write_global_agents_md(root: &Path, id: &str, content: &str) -> Result<(), String> {
    let dir = ensure_profile_dir(root, id)?;
    let path = dir.join("GLOBAL.md");
    fs::write(&path, content).map_err(|e| format!("No se pudo escribir {}: {e}", path.display()))
}

pub fn remove_profile_dir(root: &Path, id: &str) -> Result<(), String> {
    if !is_safe_id(id) {
        return Err(format!("Identificador de perfil no válido: '{id}'"));
    }
    let dir = profile_dir(root, id);
    if dir.exists() {
        fs::remove_dir_all(&dir)
            .map_err(|e| format!("No se pudo borrar {}: {e}", dir.display()))?;
    }
    Ok(())
}

/// Copia el contenido de `profiles/<source_id>/` a `profiles/<dest_id>/`,
/// conservando assets propios, `AGENTS.md` y `mcps.json`. El manifiesto se
/// escribe después con `save_manifest`, así que no se copia.
pub fn copy_profile_dir(root: &Path, source_id: &str, dest_id: &str) -> Result<(), String> {
    if !is_safe_id(source_id) {
        return Err(format!("Identificador de perfil no válido: '{source_id}'"));
    }
    if !is_safe_id(dest_id) {
        return Err(format!("Identificador de perfil no válido: '{dest_id}'"));
    }
    let source = profile_dir(root, source_id);
    if !source.is_dir() {
        return Err(format!("El perfil de origen '{source_id}' no existe"));
    }
    let dest = profile_dir(root, dest_id);
    if dest.exists() {
        return Err(format!("Ya existe un perfil con el id '{dest_id}'"));
    }
    ensure_profile_dir(root, dest_id)?;
    if let Err(error) = copy_dir_contents(&source, &dest, true) {
        let _ = fs::remove_dir_all(&dest);
        return Err(error);
    }
    Ok(())
}

fn copy_dir_contents(source: &Path, dest: &Path, top_level: bool) -> Result<(), String> {
    let entries =
        fs::read_dir(source).map_err(|e| format!("No se pudo leer {}: {e}", source.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("No se pudo leer {}: {e}", source.display()))?;
        let name = entry.file_name();
        if top_level && (name == "profile.json" || name == "template.json") {
            continue;
        }
        let from = entry.path();
        let to = dest.join(&name);
        let file_type = entry
            .file_type()
            .map_err(|e| format!("No se pudo leer {}: {e}", from.display()))?;
        if file_type.is_dir() {
            fs::create_dir_all(&to)
                .map_err(|e| format!("No se pudo crear {}: {e}", to.display()))?;
            copy_dir_contents(&from, &to, false)?;
        } else {
            fs::copy(&from, &to).map_err(|e| {
                format!(
                    "No se pudo copiar {} a {}: {e}",
                    from.display(),
                    to.display()
                )
            })?;
        }
    }
    Ok(())
}

pub fn lock_path(workspace_dir: &Path) -> PathBuf {
    workspace_dir.join("profile.lock.json")
}

pub fn read_lock(workspace_dir: &Path) -> Option<ProfileLock> {
    let raw = fs::read_to_string(lock_path(workspace_dir))
        .or_else(|_| fs::read_to_string(workspace_dir.join("template.lock.json")))
        .ok()?;
    serde_json::from_str(&raw).ok()
}

fn upsert_asset(items: &mut Vec<AssetRef>, asset: &AssetRef) {
    match items.iter_mut().find(|item| item.id == asset.id) {
        Some(existing) => *existing = asset.clone(),
        None => items.push(asset.clone()),
    }
}

/// Suma a la base los assets de otro perfil. Se usa al sembrar el worktree para
/// que la base tenga la unión de MCPs, skills y plugins de todos los roles que
/// vivirán en él; el primero que define algo manda.
pub fn merge_base_into(base: &mut ProfileLock, source: &ProfileLock) {
    for (name, config) in &source.mcps {
        base.mcps
            .entry(name.clone())
            .or_insert_with(|| config.clone());
    }
    for skill in &source.skills {
        if !base.skills.iter().any(|item| item.id == skill.id) {
            base.skills.push(skill.clone());
        }
    }
    for plugin in &source.plugins {
        if !base.plugins.iter().any(|item| item.id == plugin.id) {
            base.plugins.push(plugin.clone());
        }
    }
    for agent in &source.agents {
        upsert_asset(&mut base.agents, agent);
    }
    for command in &source.commands {
        upsert_asset(&mut base.commands, command);
    }
    for (id, filter) in &source.agent_filters {
        base.agent_filters
            .entry(id.clone())
            .or_insert_with(|| filter.clone());
    }
}

/// Suma un rol a la base del worktree: añade agentes y comandos, y actualiza sus
/// filtros. No toca MCPs, skills, plugins, permisos ni instrucciones: esa base es
/// del worktree y no debe cambiar al cambiar de rol.
pub fn merge_role_into_base(base: &mut ProfileLock, role: &ProfileLock) {
    for agent in &role.agents {
        upsert_asset(&mut base.agents, agent);
    }
    for command in &role.commands {
        upsert_asset(&mut base.commands, command);
    }
    // Los plugins son de la base del worktree: un rol no los cambia.
    for (id, filter) in &role.agent_filters {
        base.agent_filters.insert(id.clone(), filter.clone());
    }
}

pub fn write_lock(workspace_dir: &Path, lock: &ProfileLock) -> Result<(), String> {
    fs::create_dir_all(workspace_dir)
        .map_err(|e| format!("No se pudo crear {}: {e}", workspace_dir.display()))?;
    let path = lock_path(workspace_dir);
    let raw = serde_json::to_string_pretty(lock)
        .map_err(|e| format!("No se pudo serializar profile.lock.json: {e}"))?;
    let tmp = workspace_dir.join(".profile.lock.json.tmp");
    fs::write(&tmp, raw).map_err(|e| format!("No se pudo escribir {}: {e}", tmp.display()))?;
    fs::rename(&tmp, &path).map_err(|e| format!("No se pudo guardar profile.lock.json: {e}"))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn resolve_assets(
    ids: &[String],
    own_dir: &Path,
    extension: &str,
    global: &[crate::core::model::AssetInfo],
    kind: &str,
    warnings: &mut Vec<String>,
) -> Vec<AssetRef> {
    let mut refs = Vec::new();
    for id in ids {
        let own = own_dir.join(format!("{id}.{extension}"));
        if own.is_file() {
            refs.push(AssetRef {
                id: id.clone(),
                path: own.to_string_lossy().to_string(),
                source: "profile".into(),
            });
            continue;
        }
        match library::find_asset(global, id) {
            Some(asset) => refs.push(AssetRef {
                id: id.clone(),
                path: asset.path.clone(),
                source: asset.source.clone(),
            }),
            None => warnings.push(format!("El {kind} '{id}' no existe en la biblioteca")),
        }
    }
    refs
}

const PLUGIN_EXTENSIONS: [&str; 5] = ["ts", "tsx", "js", "mjs", "cjs"];

fn resolve_plugins(
    ids: &[String],
    own_dir: &Path,
    global: &[crate::core::model::AssetInfo],
    warnings: &mut Vec<String>,
) -> Vec<AssetRef> {
    let mut refs = Vec::new();
    for id in ids {
        let own = PLUGIN_EXTENSIONS
            .iter()
            .map(|ext| own_dir.join(format!("{id}.{ext}")))
            .find(|path| path.is_file());
        if let Some(own) = own {
            refs.push(AssetRef {
                id: id.clone(),
                path: own.to_string_lossy().to_string(),
                source: "profile".into(),
            });
            continue;
        }
        match library::find_asset(global, id) {
            Some(asset) => refs.push(AssetRef {
                id: id.clone(),
                path: asset.path.clone(),
                source: asset.source.clone(),
            }),
            None => warnings.push(format!("El plugin '{id}' no existe en la biblioteca")),
        }
    }
    refs
}

fn resolve_skills(
    ids: &[String],
    own_dir: &Path,
    global: &[crate::core::model::SkillInfo],
    warnings: &mut Vec<String>,
) -> Vec<SkillRef> {
    let mut refs = Vec::new();
    for id in ids {
        let own = own_dir.join(id);
        if own.join("SKILL.md").is_file() {
            refs.push(SkillRef {
                id: id.clone(),
                path: own.to_string_lossy().to_string(),
            });
            continue;
        }
        match library::find_skill(global, id) {
            Some(skill) => refs.push(SkillRef {
                id: id.clone(),
                path: skill.path.clone(),
            }),
            None => warnings.push(format!("La skill '{id}' no existe en la biblioteca")),
        }
    }
    refs
}

fn profile_mcps(dir: &Path) -> BTreeMap<String, Value> {
    let Ok(raw) = fs::read_to_string(dir.join("mcps.json")) else {
        return BTreeMap::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(&raw) else {
        return BTreeMap::new();
    };
    let Some(object) = value.as_object() else {
        return BTreeMap::new();
    };
    if let Some(servers) = object.get("servers").and_then(Value::as_object) {
        return servers
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
    }
    object
        .iter()
        .filter(|(_, value)| {
            value.is_object()
                && (value.get("type").is_some()
                    || value.get("command").is_some()
                    || value.get("url").is_some())
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

pub fn resolve_mcps(
    names: &[String],
    profile_id: Option<&str>,
    profiles_root: &Path,
    global: &[McpInfo],
) -> (BTreeMap<String, Value>, Vec<String>) {
    let own = profile_id
        .map(|id| profile_mcps(&profile_dir(profiles_root, id)))
        .unwrap_or_default();
    let mut resolved = BTreeMap::new();
    let mut warnings = Vec::new();
    for name in names {
        if let Some(config) = own.get(name) {
            resolved.insert(name.clone(), config.clone());
            continue;
        }
        match library::find_mcp(global, name) {
            Some(mcp) => {
                resolved.insert(name.clone(), mcp.config.clone());
            }
            None => warnings.push(format!(
                "El MCP '{name}' no existe ni en el perfil ni en la config global"
            )),
        }
    }
    (resolved, warnings)
}

/// Congela la selección del perfil para un workspace.
pub fn freeze(
    manifest: &ProfileManifest,
    profiles_root: &Path,
) -> Result<(ProfileLock, Vec<String>), String> {
    let lib = library::scan();
    freeze_with(manifest, profiles_root, &lib)
}

pub fn freeze_with(
    manifest: &ProfileManifest,
    profiles_root: &Path,
    lib: &Library,
) -> Result<(ProfileLock, Vec<String>), String> {
    let dir = ensure_profile_dir(profiles_root, &manifest.id)?;
    let mut warnings = Vec::new();

    let agents = resolve_assets(
        &manifest.agents,
        &dir.join("agents"),
        "md",
        &lib.agents,
        "agente",
        &mut warnings,
    );
    let commands = resolve_assets(
        &manifest.commands,
        &dir.join("commands"),
        "md",
        &lib.commands,
        "comando",
        &mut warnings,
    );
    let plugins = resolve_plugins(
        &manifest.plugins,
        &dir.join("plugins"),
        &lib.plugins,
        &mut warnings,
    );
    let skills = resolve_skills(
        &manifest.skills,
        &dir.join("skills"),
        &lib.skills,
        &mut warnings,
    );
    let (mut mcps, mcp_warnings) =
        resolve_mcps(&manifest.mcps, Some(&manifest.id), profiles_root, &lib.mcps);
    warnings.extend(mcp_warnings);

    // Por defecto las tools de un MCP llegan al modelo a través de Code Mode.
    // `direct_mcps` las lista directamente, a cambio de más tokens por request.
    for name in &manifest.direct_mcps {
        if let Some(config) = mcps.get_mut(name).and_then(Value::as_object_mut) {
            config.insert("codemode".into(), Value::Bool(false));
        }
    }

    let lock = ProfileLock {
        profile_id: Some(manifest.id.clone()),
        profile_version: Some(manifest.version),
        repo_profile_revision: Some(manifest.version),
        global_agents_md: Some(read_global_agents_md(profiles_root, &manifest.id))
            .filter(|text| !text.trim().is_empty()),
        repo_agents_md: Some(read_agents_md(profiles_root, &manifest.id))
            .filter(|text| !text.is_empty()),
        subprofile_id: None,
        subprofile_version: None,
        subprofile_agents_md: None,
        feature_global_agents_md: None,
        feature_repo_agents_md: None,
        feature_subprofile_agents_md: None,
        frozen_at: now_ms(),
        agents,
        commands,
        plugins,
        plugin_packages: manifest.plugin_packages.clone(),
        skills,
        mcps,
        models: manifest.models.clone(),
        model: manifest
            .model
            .clone()
            .or_else(|| manifest.models.first().cloned()),
        provider_discovery: manifest.provider_discovery.clone(),
        tools: manifest.tools.clone(),
        permissions: manifest.permissions.clone(),
        agent_filters: manifest.agent_filters.clone(),
        // La capa `agents_md` es del worktree/feature. La del perfil se guarda
        // aparte en `repo_agents_md` para no pisarla al editar el worktree.
        agents_md: None,
    };
    Ok((lock, warnings))
}

/// Añade (o reemplaza) la capa AGENTS.md de un subperfil en la base congelada.
pub fn apply_subprofile(lock: &mut ProfileLock, subprofile: Option<&crate::core::model::Subprofile>) {
    match subprofile {
        Some(subprofile) => {
            lock.subprofile_id = Some(subprofile.id.clone());
            lock.subprofile_version = Some(subprofile.version);
            lock.subprofile_agents_md =
                Some(subprofile.instructions.clone()).filter(|text| !text.trim().is_empty());
        }
        None => {
            lock.subprofile_id = None;
            lock.subprofile_version = None;
            lock.subprofile_agents_md = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{AssetInfo, Library, McpInfo, SkillInfo};
    use serde_json::json;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-template-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn library() -> Library {
        Library {
            agents: vec![AssetInfo {
                id: "reviewer".into(),
                name: "reviewer".into(),
                description: String::new(),
                path: "/global/agents/reviewer.md".into(),
                source: "global".into(),
            }],
            commands: vec![],
            plugins: vec![],
            skills: vec![SkillInfo {
                id: "testing".into(),
                name: "testing".into(),
                description: String::new(),
                path: "/global/skills/testing".into(),
                source: "global".into(),
            }],
            mcps: vec![McpInfo {
                name: "context-mode".into(),
                config: json!({ "type": "local", "command": ["context-mode"] }),
                source: "global".into(),
            }],
        }
    }

    fn manifest() -> ProfileManifest {
        ProfileManifest {
            id: "backend".into(),
            name: "Backend".into(),
            description: String::new(),
            version: 3,
            agents: vec!["reviewer".into()],
            skills: vec!["testing".into(), "missing".into()],
            mcps: vec!["context-mode".into(), "remote".into()],
            direct_mcps: vec![],
            commands: vec![],
            plugins: vec![],
            plugin_packages: vec![],
            models: vec!["provider/model".into()],
            model: Some("provider/model".into()),
            model_policy: None,
            provider_discovery: BTreeMap::new(),
            tools: None,
            permissions: vec![],
            agent_filters: BTreeMap::new(),
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn model_policy_is_optional_and_roundtrips() {
        let legacy: ProfileManifest =
            serde_json::from_str(r#"{"id":"viejo","name":"Viejo"}"#).unwrap();
        assert!(legacy.model_policy.is_none());
        let serialized = serde_json::to_value(&legacy).unwrap();
        assert!(serialized.get("modelPolicy").is_none());

        let mut manifest = manifest();
        manifest.model_policy = Some(crate::core::model::ModelPolicy {
            agents: BTreeMap::from([("implementer".into(), "openai/gpt".into())]),
            steps: BTreeMap::from([("implement".into(), "anthropic/claude".into())]),
            escalation: Some("openai/gpt".into()),
        });
        let json = serde_json::to_string(&manifest).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["modelPolicy"]["agents"]["implementer"], "openai/gpt");
        assert_eq!(
            value["modelPolicy"]["steps"]["implement"],
            "anthropic/claude"
        );
        assert_eq!(value["modelPolicy"]["escalation"], "openai/gpt");

        let parsed: ProfileManifest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.model_policy, manifest.model_policy);
    }

    #[test]
    fn provider_discovery_is_optional_and_frozen_with_the_profile() {
        let legacy: ProfileManifest =
            serde_json::from_str(r#"{"id":"viejo","name":"Viejo"}"#).unwrap();
        assert!(legacy.provider_discovery.is_empty());
        let serialized = serde_json::to_value(&legacy).unwrap();
        assert!(serialized.get("providerDiscovery").is_none());

        let root = temp_dir("provider-discovery");
        let mut manifest = manifest();
        manifest.provider_discovery = BTreeMap::from([
            (
                "ollama".into(),
                crate::core::model::ProviderDiscoveryFormat::Openai,
            ),
            (
                "gateway".into(),
                crate::core::model::ProviderDiscoveryFormat::Openrouter,
            ),
        ]);

        let (lock, _warnings) = freeze_with(&manifest, &root, &library()).unwrap();

        assert_eq!(
            lock.provider_discovery.get("ollama"),
            Some(&crate::core::model::ProviderDiscoveryFormat::Openai)
        );
        assert_eq!(
            lock.provider_discovery.get("gateway"),
            Some(&crate::core::model::ProviderDiscoveryFormat::Openrouter)
        );
        let value = serde_json::to_value(&lock).unwrap();
        assert_eq!(value["providerDiscovery"]["ollama"], "openai");
        assert_eq!(value["providerDiscovery"]["gateway"], "openrouter");
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn template_assets_win_over_the_global_library() {
        let root = temp_dir("freeze");
        let dir = ensure_profile_dir(&root, "backend").unwrap();
        fs::write(dir.join("agents/reviewer.md"), "# propio").unwrap();
        fs::write(dir.join("AGENTS.md"), "instrucciones del template").unwrap();
        fs::write(dir.join("GLOBAL.md"), "global del template").unwrap();
        fs::write(
            dir.join("mcps.json"),
            r#"{"remote": {"type": "remote", "url": "https://x"}}"#,
        )
        .unwrap();

        let (lock, warnings) = freeze_with(&manifest(), &root, &library()).unwrap();

        assert_eq!(lock.profile_version, Some(3));
        assert_eq!(lock.repo_profile_revision, Some(3));
        assert_eq!(
            lock.agents[0].path,
            dir.join("agents/reviewer.md").to_string_lossy()
        );
        assert_eq!(lock.agents[0].source, "profile");
        assert_eq!(lock.skills[0].path, "/global/skills/testing");
        assert!(lock.mcps.contains_key("remote"));
        assert!(lock.mcps.contains_key("context-mode"));
        assert_eq!(
            lock.repo_agents_md.as_deref(),
            Some("instrucciones del template")
        );
        assert_eq!(
            lock.global_agents_md.as_deref(),
            Some("global del template")
        );
        assert!(lock.agents_md.is_none());
        assert!(
            warnings.iter().any(|warning| warning.contains("missing")),
            "{warnings:?}"
        );
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn direct_mcps_disable_code_mode_in_the_frozen_lock() {
        let root = temp_dir("direct-mcps");
        let mut manifest = manifest();
        manifest.direct_mcps = vec!["context-mode".into()];

        let (lock, _) = freeze_with(&manifest, &root, &library()).unwrap();

        assert_eq!(lock.mcps["context-mode"]["codemode"], json!(false));
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn lock_roundtrips_through_the_workspace_dir() {
        let root = temp_dir("lock");
        let workspace = root.join("ws");
        let (lock, _) = freeze_with(&manifest(), &root, &library()).unwrap();

        write_lock(&workspace, &lock).unwrap();
        let read = read_lock(&workspace).expect("lock");

        assert_eq!(read.profile_id.as_deref(), Some("backend"));
        assert_eq!(read.skills.len(), 1);
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn reads_the_legacy_template_lock() {
        let root = std::env::temp_dir().join(format!(
            "opentemplates-legacy-lock-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("template.lock.json"),
            r#"{"templateId":"backend","templateVersion":2}"#,
        )
        .unwrap();

        let lock = read_lock(&root).expect("lock legado");

        assert_eq!(lock.profile_id.as_deref(), Some("backend"));
        assert_eq!(lock.profile_version, Some(2));
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn copies_the_profile_content_without_its_manifest() {
        let root = temp_dir("copy");
        let source = ensure_profile_dir(&root, "backend").unwrap();
        fs::write(source.join("AGENTS.md"), "instrucciones").unwrap();
        fs::write(source.join("agents/reviewer.md"), "# revisor").unwrap();
        fs::write(
            source.join("mcps.json"),
            r#"{"remote": {"type": "remote", "url": "https://x"}}"#,
        )
        .unwrap();
        fs::write(source.join("profile.json"), "{}").unwrap();

        copy_profile_dir(&root, "backend", "copia").unwrap();

        let dest = profile_dir(&root, "copia");
        assert_eq!(
            fs::read_to_string(dest.join("AGENTS.md")).unwrap(),
            "instrucciones"
        );
        assert_eq!(
            fs::read_to_string(dest.join("agents/reviewer.md")).unwrap(),
            "# revisor"
        );
        assert!(dest.join("mcps.json").is_file());
        assert!(!dest.join("profile.json").exists());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn refuses_to_overwrite_an_existing_profile_dir() {
        let root = temp_dir("copy-exists");
        ensure_profile_dir(&root, "backend").unwrap();
        ensure_profile_dir(&root, "copia").unwrap();

        let error = copy_profile_dir(&root, "backend", "copia").unwrap_err();

        assert!(error.contains("Ya existe"), "{error}");
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn merge_base_sums_mcps_skills_and_plugins() {
        let mut base = ProfileLock {
            skills: vec![SkillRef {
                id: "testing".into(),
                path: "/a/testing".into(),
            }],
            mcps: BTreeMap::from([("postgres".to_string(), serde_json::json!({ "url": "a" }))]),
            plugins: vec![AssetRef {
                id: "guard".into(),
                path: "/a/guard.ts".into(),
                source: "profile".into(),
            }],
            ..ProfileLock::default()
        };
        let other = ProfileLock {
            skills: vec![
                SkillRef {
                    id: "testing".into(),
                    path: "/b/testing".into(),
                },
                SkillRef {
                    id: "front".into(),
                    path: "/b/front".into(),
                },
            ],
            mcps: BTreeMap::from([
                ("postgres".to_string(), serde_json::json!({ "url": "b" })),
                ("redis".to_string(), serde_json::json!({ "url": "b" })),
            ]),
            plugins: vec![AssetRef {
                id: "docs".into(),
                path: "/b/docs.ts".into(),
                source: "profile".into(),
            }],
            ..ProfileLock::default()
        };

        merge_base_into(&mut base, &other);

        assert_eq!(base.skills.len(), 2);
        assert!(base.skills.iter().any(|skill| skill.id == "front"));
        assert_eq!(base.mcps.len(), 2);
        assert_eq!(base.mcps["postgres"], serde_json::json!({ "url": "a" }));
        assert!(base.mcps.contains_key("redis"));
        assert_eq!(base.plugins.len(), 2);
    }

    #[test]
    fn rejects_a_missing_source_profile() {
        let root = temp_dir("copy-missing");
        ensure_profile_dir(&root, "backend").unwrap();

        let error = copy_profile_dir(&root, "fantasma", "otro").unwrap_err();

        assert!(error.contains("no existe"), "{error}");
        assert!(!profile_dir(&root, "otro").exists());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn applies_a_subprofile_as_an_extra_agents_layer() {
        let mut lock = ProfileLock::default();
        let subprofile = crate::core::model::Subprofile {
            id: "sub-web".into(),
            repo_id: Some("r1".into()),
            name: "Web".into(),
            instructions: "solo front".into(),
            version: 4,
            created_at: 0,
            updated_at: 0,
        };

        apply_subprofile(&mut lock, Some(&subprofile));

        assert_eq!(lock.subprofile_id.as_deref(), Some("sub-web"));
        assert_eq!(lock.subprofile_version, Some(4));
        assert_eq!(lock.subprofile_agents_md.as_deref(), Some("solo front"));

        apply_subprofile(&mut lock, None);
        assert!(lock.subprofile_id.is_none());
        assert!(lock.subprofile_agents_md.is_none());
    }
}
