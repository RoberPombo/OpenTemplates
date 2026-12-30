use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use walkdir::WalkDir;

use crate::core::library;
use crate::core::model::{McpInfo, ProfileLock, ProviderDiscoveryFormat, SkillRef, Workspace};
use crate::core::profiles;

pub fn global_config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("opencode")
}

pub fn global_config_path() -> Option<PathBuf> {
    let dir = global_config_dir();
    for name in ["opencode.jsonc", "opencode.json"] {
        let path = dir.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

pub fn read_global_config() -> (Value, Option<String>) {
    let Some(path) = global_config_path() else {
        return (json!({}), None);
    };
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(err) => {
            return (
                json!({}),
                Some(format!("No se pudo leer {}: {err}", path.display())),
            );
        }
    };
    match json5::from_str::<Value>(&raw) {
        Ok(value) if value.is_object() => (value, None),
        Ok(_) => (
            json!({}),
            Some("La configuración global no es un objeto".into()),
        ),
        Err(err) => (
            json!({}),
            Some(format!("JSON inválido en {}: {err}", path.display())),
        ),
    }
}

pub fn mcp_map(global: &Value) -> Map<String, Value> {
    let Some(mcp) = global.get("mcp") else {
        return Map::new();
    };
    if let Some(servers) = mcp.get("servers").and_then(Value::as_object) {
        return servers.clone();
    }
    let Some(direct) = mcp.as_object() else {
        return Map::new();
    };
    direct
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

pub fn list_mcps() -> Vec<McpInfo> {
    let (global, _) = read_global_config();
    let mut items: Vec<McpInfo> = mcp_map(&global)
        .into_iter()
        .map(|(name, config)| McpInfo {
            name,
            config,
            source: "global".into(),
        })
        .collect();
    items.sort_by_key(|a| a.name.to_lowercase());
    items
}

/// Identificadores de proveedores propios declarados en `providers` de la
/// configuración global, ordenados para el selector de perfiles.
pub fn provider_ids(global: &Value) -> Vec<String> {
    let mut ids: Vec<String> = global
        .get("providers")
        .and_then(Value::as_object)
        .map(|providers| providers.keys().cloned().collect())
        .unwrap_or_default();
    ids.sort();
    ids
}

/// Aplica el descubrimiento de modelos del perfil sobre los proveedores que ya
/// vienen de la config global (`providers.<id>.discovery.format`). Conserva el
/// resto de campos del proveedor y de su `discovery` (p. ej. `path`).
fn apply_provider_discovery(
    root: &mut Value,
    discovery: &BTreeMap<String, ProviderDiscoveryFormat>,
    warnings: &mut Vec<String>,
) {
    if discovery.is_empty() {
        return;
    }
    let Some(providers) = root.get_mut("providers").and_then(Value::as_object_mut) else {
        for provider_id in discovery.keys() {
            warnings.push(format!(
                "El proveedor '{provider_id}' del descubrimiento no existe en la config global"
            ));
        }
        return;
    };
    for (provider_id, format) in discovery {
        let Some(provider) = providers
            .get_mut(provider_id)
            .and_then(Value::as_object_mut)
        else {
            warnings.push(format!(
                "El proveedor '{provider_id}' del descubrimiento no existe en la config global"
            ));
            continue;
        };
        let mut settings = provider
            .get("discovery")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        settings.insert("format".into(), json!(format.as_str()));
        provider.insert("discovery".into(), Value::Object(settings));
    }
}

/// Nombre normalizado que opencode da a las tools de un servidor MCP:
/// `<server>_<tool>`, con todo lo que no sea letra, número, `_` o `-` como `_`.
fn normalize_mcp_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Config aislada del workspace antes de escribirla a disco.
pub fn render_config(
    workspace: &Workspace,
    lock: Option<&ProfileLock>,
    global: &Value,
) -> (Value, Vec<String>) {
    let mut warnings = Vec::new();
    let available = mcp_map(global);
    let mut root = if global.is_object() {
        global.clone()
    } else {
        json!({})
    };
    if let Some(obj) = root.as_object_mut() {
        for key in [
            "mcp",
            "skills",
            "instructions",
            "agents",
            "agent",
            "commands",
            "plugins",
            "plugin",
        ] {
            obj.remove(key);
        }
        obj.entry("$schema")
            .or_insert_with(|| json!("https://opencode.ai/config.json"));
    }

    let mut servers = Map::new();
    match lock {
        Some(lock) => {
            for (name, config) in &lock.mcps {
                let mut config = config.clone();
                if let Some(obj) = config.as_object_mut() {
                    obj.insert(
                        "disabled".into(),
                        Value::Bool(workspace.disabled_mcps.contains(name)),
                    );
                }
                servers.insert(name.clone(), config);
            }
        }
        None => {
            for name in &workspace.mcp_names {
                match available.get(name) {
                    Some(config) => {
                        let mut config = config.clone();
                        if let Some(obj) = config.as_object_mut() {
                            obj.insert(
                                "disabled".into(),
                                Value::Bool(workspace.disabled_mcps.contains(name)),
                            );
                        }
                        servers.insert(name.clone(), config);
                    }
                    None => {
                        warnings.push(format!("El MCP '{name}' ya no existe en la config global"))
                    }
                }
            }
        }
    }
    let server_names: Vec<String> = servers.keys().cloned().collect();
    root["mcp"] = json!({ "servers": servers });

    let mut skill_refs: Vec<&SkillRef> = match lock {
        Some(lock) => lock.skills.iter().collect(),
        None => workspace.skills.iter().collect(),
    };
    skill_refs.retain(|skill| !workspace.disabled_skills.contains(&skill.id));
    let mut skill_roots: Vec<String> = Vec::new();
    for skill in &skill_refs {
        let path = PathBuf::from(&skill.path);
        let root_dir = path.parent().unwrap_or(path.as_path());
        let root_dir = root_dir.to_string_lossy().to_string();
        if !skill_roots.contains(&root_dir) {
            skill_roots.push(root_dir);
        }
    }
    root["skills"] = json!(skill_roots);

    let mut permissions = root
        .get("permissions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    permissions.retain(|rule| rule.get("action").and_then(Value::as_str) != Some("skill"));
    if let Some(lock) = lock {
        for rule in &lock.permissions {
            if rule.get("action").and_then(Value::as_str) != Some("skill") {
                permissions.push(rule.clone());
            }
        }
    }
    permissions.push(json!({ "action": "skill", "resource": "*", "effect": "deny" }));
    let mut allowed: Vec<String> = skill_refs.iter().map(|s| s.id.clone()).collect();
    for builtin in ["opencode", "report"] {
        if !allowed.iter().any(|id| id == builtin) {
            allowed.push(builtin.to_string());
        }
    }
    for id in allowed {
        permissions.push(json!({ "action": "skill", "resource": id, "effect": "allow" }));
    }
    root["permissions"] = Value::Array(permissions);

    // Recorte por agente: la base sigue cargada en el servidor y el agente
    // deniega lo que no le toca. No entra en la huella (ver context.rs), así que
    // cambiar un rol no levanta otro servidor.
    let agent_filters = lock
        .map(|lock| lock.agent_filters.clone())
        .unwrap_or_default();
    if !agent_filters.is_empty() {
        let mut agents = Map::new();
        for (agent_id, filter) in &agent_filters {
            let mut rules: Vec<Value> = Vec::new();
            if let Some(skills) = &filter.skills {
                for skill in &skill_refs {
                    if !skills.iter().any(|id| id == &skill.id) {
                        rules.push(json!({
                            "action": "skill",
                            "resource": skill.id,
                            "effect": "deny"
                        }));
                    }
                }
            }
            if let Some(mcps) = &filter.mcps {
                for name in &server_names {
                    if !mcps.iter().any(|mcp| mcp == name) {
                        rules.push(json!({
                            "action": format!("{}_*", normalize_mcp_name(name)),
                            "resource": "*",
                            "effect": "deny"
                        }));
                    }
                }
            }
            if !rules.is_empty() {
                agents.insert(agent_id.clone(), json!({ "permissions": rules }));
            }
        }
        if !agents.is_empty() {
            root["agents"] = Value::Object(agents);
        }
    }

    // El modelo por defecto del perfil se escribe en la config para que lo hereden
    // los agentes que no tengan uno asignado.
    let model = match lock {
        Some(lock) => lock.model.clone().or_else(|| lock.models.first().cloned()),
        None => None,
    }
    .or_else(|| workspace.model.clone())
    .filter(|model| !model.trim().is_empty());
    if let Some(model) = model {
        root["model"] = json!(model);
    }
    if let Some(tools) = lock.and_then(|lock| lock.tools.clone()) {
        root["tools"] = tools;
    }
    if let Some(lock) = lock {
        apply_provider_discovery(&mut root, &lock.provider_discovery, &mut warnings);
    }

    // Los flags experimentales son por workspace y opt-in: solo se escriben
    // cuando están activos. Así un workspace existente con los flags apagados
    // conserva su config y su huella, y no se crea un contexto nuevo al
    // actualizar la app.
    let flags = [
        (workspace.experimental_todo, "todo"),
        (workspace.experimental_full_codemode, "full_codemode"),
        (workspace.experimental_session_asset, "session_asset"),
    ];
    if flags.iter().any(|(enabled, _)| *enabled) {
        let mut experimental = root
            .get("experimental")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (enabled, key) in flags {
            if enabled {
                experimental.insert(key.into(), Value::Bool(true));
            }
        }
        root["experimental"] = Value::Object(experimental);
    }

    if let Some(lock) = lock {
        let mut plugins: Vec<String> = lock.plugins.iter().map(|p| p.path.clone()).collect();
        plugins.extend(lock.plugin_packages.iter().cloned());
        if !plugins.is_empty() {
            root["plugins"] = json!(plugins);
        }
    }

    (root, warnings)
}

fn reset_asset_dir(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {
            fs::remove_dir_all(path)
                .map_err(|e| format!("No se pudo limpiar {}: {e}", path.display()))?;
        }
        Ok(_) => {
            fs::remove_file(path)
                .map_err(|e| format!("No se pudo limpiar {}: {e}", path.display()))?;
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(format!("No se pudo leer {}: {err}", path.display())),
    }
    fs::create_dir_all(path).map_err(|e| format!("No se pudo crear {}: {e}", path.display()))
}

#[cfg(unix)]
fn symlink_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(src, dst)
}

#[cfg(not(unix))]
fn symlink_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::copy(src, dst).map(|_| ())
}

/// Symlink idempotente que respeta symlinks colgantes ya existentes.
#[cfg(unix)]
fn ensure_symlink(src: &Path, dst: &Path) {
    if !src.exists() {
        return;
    }
    if fs::symlink_metadata(dst).is_ok() {
        return;
    }
    let _ = std::os::unix::fs::symlink(src, dst);
}

#[cfg(not(unix))]
fn ensure_symlink(_src: &Path, _dst: &Path) {}

fn sync_asset_dir(
    config_dir: &Path,
    dir_name: &str,
    refs: &[crate::core::model::AssetRef],
    markdown: bool,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let dir = config_dir.join(dir_name);
    reset_asset_dir(&dir)?;
    for asset in refs {
        let src = PathBuf::from(&asset.path);
        if !src.is_file() {
            warnings.push(format!(
                "El asset '{}' apunta a una ruta que ya no existe: {}",
                asset.id, asset.path
            ));
            continue;
        }
        let file_name = if markdown {
            format!("{}.md", asset.id)
        } else {
            src.file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| asset.id.clone())
        };
        let dst = dir.join(file_name);
        if fs::symlink_metadata(&dst).is_ok() {
            fs::remove_file(&dst)
                .map_err(|e| format!("No se pudo reemplazar {}: {e}", dst.display()))?;
        }
        symlink_file(&src, &dst)
            .map_err(|e| format!("No se pudo enlazar {}: {e}", dst.display()))?;
    }
    Ok(())
}

const SKIP_DIRS: [&str; 8] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    "vendor",
    ".venv",
];

/// `AGENTS.md` del repo, en orden padre → hijo.
fn repo_agents_files(root: &Path) -> Vec<(String, String)> {
    if !root.is_dir() {
        return Vec::new();
    }
    let mut found: Vec<(usize, String, String)> = Vec::new();
    for entry in WalkDir::new(root)
        .max_depth(6)
        .into_iter()
        .filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            entry.depth() == 0 || (!SKIP_DIRS.contains(&name.as_ref()) && !name.starts_with('.'))
        })
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() || entry.file_name() != "AGENTS.md" {
            continue;
        }
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();
        let depth = path.components().count();
        let content = fs::read_to_string(path).unwrap_or_default();
        if content.trim().is_empty() {
            continue;
        }
        found.push((depth, relative, content));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    found
        .into_iter()
        .map(|(_, path, content)| (path, content))
        .collect()
}

/// Capas del AGENTS.md combinado. Las capas `feature_*` se suman después de la
/// capa del perfil correspondiente, para que una feature pueda ajustar reglas
/// sin tocar el perfil ni los AGENTS.md reales del checkout.
#[derive(Default)]
pub struct AgentsLayers<'a> {
    pub worktree_md: Option<&'a str>,
    pub global_md: Option<&'a str>,
    pub profile_global_md: Option<&'a str>,
    pub feature_global_md: Option<&'a str>,
    pub repo_md: Option<&'a str>,
    pub feature_repo_md: Option<&'a str>,
    pub subprofile_md: Option<&'a str>,
    pub feature_subprofile_md: Option<&'a str>,
    pub repo_files: &'a [(String, String)],
    pub issue: Option<&'a crate::core::model::IssueRef>,
}

impl<'a> AgentsLayers<'a> {
    pub fn from_lock(
        lock: Option<&'a ProfileLock>,
        global_md: Option<&'a str>,
        repo_files: &'a [(String, String)],
        issue: Option<&'a crate::core::model::IssueRef>,
    ) -> Self {
        Self {
            worktree_md: lock.and_then(|lock| lock.agents_md.as_deref()),
            global_md,
            profile_global_md: lock.and_then(|lock| lock.global_agents_md.as_deref()),
            feature_global_md: lock.and_then(|lock| lock.feature_global_agents_md.as_deref()),
            repo_md: lock.and_then(|lock| lock.repo_agents_md.as_deref()),
            feature_repo_md: lock.and_then(|lock| lock.feature_repo_agents_md.as_deref()),
            subprofile_md: lock.and_then(|lock| lock.subprofile_agents_md.as_deref()),
            feature_subprofile_md: lock
                .and_then(|lock| lock.feature_subprofile_agents_md.as_deref()),
            repo_files,
            issue,
        }
    }
}

fn push_layer(sections: &mut Vec<String>, title: &str, parts: &[Option<&str>]) {
    let text = parts
        .iter()
        .filter_map(|part| *part)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if !text.is_empty() {
        sections.push(format!("## {title}\n\n{text}"));
    }
}

pub fn build_agents_md(layers: AgentsLayers<'_>) -> String {
    let mut sections: Vec<String> = Vec::new();
    sections.push(
        "# AGENTS.md combinado\n\n<!-- Generado por OpenTemplates. No editar a mano: se regenera al arrancar o al reaplicar la base del worktree. -->".into(),
    );
    push_layer(
        &mut sections,
        "Instrucciones globales",
        &[
            layers.global_md,
            layers.profile_global_md,
            layers.feature_global_md,
        ],
    );
    push_layer(
        &mut sections,
        "Instrucciones del worktree",
        &[layers.worktree_md],
    );
    if !layers.repo_files.is_empty() {
        let mut part = String::from("## AGENTS.md del checkout\n");
        for (path, content) in layers.repo_files {
            part.push_str(&format!("\n### `{path}`\n\n{}\n", content.trim()));
        }
        sections.push(part.trim_end().to_string());
    }
    // Las capas del perfil y de la feature van después del checkout para que
    // puedan ajustar las reglas del repo sin escribir sus AGENTS.md.
    push_layer(
        &mut sections,
        "Instrucciones del repositorio",
        &[layers.repo_md, layers.feature_repo_md],
    );
    push_layer(
        &mut sections,
        "Instrucciones del subperfil",
        &[layers.subprofile_md, layers.feature_subprofile_md],
    );
    if let Some(issue) = layers.issue {
        let mut part = format!(
            "## Issue #{}{}\n\nLos detalles están en `ISSUE.md`, en la carpeta del workspace.",
            issue.number,
            if issue.title.is_empty() {
                String::new()
            } else {
                format!(" — {}", issue.title)
            }
        );
        if let Some(url) = issue.url.as_deref().filter(|url| !url.is_empty()) {
            part.push_str(&format!("\n\n{url}"));
        }
        sections.push(part);
    }
    format!("{}\n", sections.join("\n\n"))
}

fn write_replacing(path: &Path, content: &str) -> Result<(), String> {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.is_dir() && !meta.file_type().is_symlink() {
            return Err(format!("'{}' es una carpeta", path.display()));
        }
        // Nunca escribir a través del symlink al AGENTS.md global.
        fs::remove_file(path)
            .map_err(|e| format!("No se pudo reemplazar {}: {e}", path.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("No se pudo escribir {}: {e}", path.display()))
}

pub struct Materialized {
    pub config_path: PathBuf,
    pub agents_path: PathBuf,
    pub warnings: Vec<String>,
}

/// Config y AGENTS.md que produce un workspace, antes de escribir nada.
/// Separar el cálculo de la escritura permite calcular la huella del contexto
/// y reutilizar el mismo resultado para materializar.
pub struct Plan {
    pub config: Value,
    pub agents_md: String,
    pub warnings: Vec<String>,
    pub lock: Option<ProfileLock>,
    pub global_dir: PathBuf,
}

/// Calcula la config del workspace a partir del lock congelado (si existe) o de
/// los campos del propio workspace (workspaces ad-hoc de la v1).
pub fn plan(
    workspace: &Workspace,
    workspace_dir: &Path,
    global_dir: &Path,
    global_config: &Value,
) -> Plan {
    let lock = profiles::read_lock(workspace_dir);
    plan_with_lock(workspace, lock, global_dir, global_config)
}

/// Igual que `plan`, pero con una selección de perfil explícita. Permite
/// materializar un perfil concreto sin tocar el lock por defecto del workspace.
pub fn plan_with_lock(
    workspace: &Workspace,
    lock: Option<ProfileLock>,
    global_dir: &Path,
    global_config: &Value,
) -> Plan {
    let (mut root, warnings) = render_config(workspace, lock.as_ref(), global_config);

    let allowed: Vec<String> = match &lock {
        Some(lock) => lock.skills.iter().map(|skill| skill.id.clone()).collect(),
        None => workspace
            .skills
            .iter()
            .map(|skill| skill.id.clone())
            .collect(),
    };
    let allowed: Vec<String> = allowed
        .into_iter()
        .filter(|id| !workspace.disabled_skills.contains(id))
        .collect();
    for skill in library::list_skills(Some(&workspace.project_path)) {
        if !allowed.contains(&skill.id)
            && let Some(permissions) = root.get_mut("permissions").and_then(Value::as_array_mut)
        {
            permissions.push(json!({
                "action": "skill",
                "resource": skill.id,
                "effect": "deny"
            }));
        }
    }

    let global_md = fs::read_to_string(global_dir.join("AGENTS.md")).ok();
    let repo_files = repo_agents_files(Path::new(&workspace.project_path));
    let agents_md = build_agents_md(AgentsLayers::from_lock(
        lock.as_ref(),
        global_md.as_deref(),
        &repo_files,
        workspace.issue.as_ref(),
    ));

    Plan {
        config: root,
        agents_md,
        warnings,
        lock,
        global_dir: global_dir.to_path_buf(),
    }
}

/// Escribe un plan ya calculado en el directorio de contexto indicado.
pub fn write_plan(
    workspace: &Workspace,
    workspace_dir: &Path,
    context_dir: &Path,
    plan: &Plan,
) -> Result<Materialized, String> {
    let mut warnings = plan.warnings.clone();
    let config_dir = context_dir.join("xdg/opencode");
    fs::create_dir_all(&config_dir)
        .map_err(|e| format!("No se pudo crear {}: {e}", config_dir.display()))?;

    match &plan.lock {
        Some(lock) => {
            sync_asset_dir(&config_dir, "agents", &lock.agents, true, &mut warnings)?;
            sync_asset_dir(&config_dir, "commands", &lock.commands, true, &mut warnings)?;
            sync_asset_dir(&config_dir, "plugins", &lock.plugins, false, &mut warnings)?;
        }
        None => {
            // Workspace v1/ad-hoc: conserva el comportamiento anterior.
            ensure_symlink(&plan.global_dir.join("agents"), &config_dir.join("agents"));
            ensure_symlink(
                &plan.global_dir.join("commands"),
                &config_dir.join("commands"),
            );
            ensure_symlink(
                &plan.global_dir.join("plugins"),
                &config_dir.join("plugins"),
            );
        }
    }

    if let Some(issue) = &workspace.issue {
        fs::write(
            workspace_dir.join("ISSUE.md"),
            crate::core::issue::markdown(issue),
        )
        .map_err(|e| format!("No se pudo escribir ISSUE.md: {e}"))?;
    }

    let agents_path = config_dir.join("AGENTS.md");
    write_replacing(&agents_path, &plan.agents_md)?;

    let config_path = config_dir.join("opencode.json");
    let pretty = serde_json::to_string_pretty(&plan.config)
        .map_err(|e| format!("No se pudo serializar la config: {e}"))?;
    let tmp = config_dir.join(".opencode.json.tmp");
    fs::write(&tmp, pretty).map_err(|e| format!("No se pudo escribir {}: {e}", tmp.display()))?;
    fs::rename(&tmp, &config_path).map_err(|e| format!("No se pudo mover la config: {e}"))?;

    Ok(Materialized {
        config_path,
        agents_path,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{AgentFilter, AssetRef, IssueRef, SkillRef, WorkspaceMode};
    use std::collections::BTreeMap;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-config-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn workspace() -> Workspace {
        Workspace {
            id: "ws".into(),
            name: "programar".into(),
            project_path: "/tmp/project".into(),
            mcp_names: vec!["alpha".into()],
            skills: vec![SkillRef {
                id: "testing".into(),
                path: "/skills/testing".into(),
            }],
            model: Some("provider/model".into()),
            mode: WorkspaceMode::Adhoc,
            ..Workspace::default()
        }
    }

    #[test]
    fn keeps_only_selected_mcps_and_skills() {
        let global = json!({
            "model": "global/model",
            "mcp": {
                "servers": {
                    "alpha": { "type": "local", "command": ["run"], "disabled": true },
                    "beta": { "type": "remote", "url": "https://beta.example/mcp" }
                }
            },
            "skills": { "paths": ["/skills"] },
            "permissions": [
                { "action": "bash", "resource": "*", "effect": "allow" },
                { "action": "skill", "resource": "*", "effect": "allow" }
            ]
        });

        let (config, warnings) = render_config(&workspace(), None, &global);

        assert!(warnings.is_empty());
        assert!(config["mcp"]["servers"].get("alpha").is_some());
        assert!(config["mcp"]["servers"].get("beta").is_none());
        assert_eq!(config["mcp"]["servers"]["alpha"]["disabled"], false);
        assert_eq!(config["model"], "provider/model");
        assert_eq!(config["skills"], json!(["/skills"]));
        assert!(config.get("instructions").is_none() || config["instructions"].is_null());

        let permissions = config["permissions"].as_array().unwrap();
        let skill_rules: Vec<&Value> = permissions
            .iter()
            .filter(|rule| rule["action"] == "skill")
            .collect();
        assert_eq!(skill_rules[0]["resource"], "*");
        assert_eq!(skill_rules[0]["effect"], "deny");
        assert!(
            skill_rules
                .iter()
                .any(|rule| { rule["resource"] == "testing" && rule["effect"] == "allow" })
        );
        assert!(
            permissions
                .iter()
                .any(|rule| rule["action"] == "bash" && rule["effect"] == "allow")
        );
    }

    #[test]
    fn writes_the_experimental_todo_flag_per_workspace() {
        let global = json!({
            "experimental": {
                "artifacts": true
            }
        });

        let (config, _) = render_config(&workspace(), None, &global);
        assert!(config["experimental"].get("todo").is_none());
        assert_eq!(config["experimental"]["artifacts"], true);

        // Apagado con una global sin `experimental` no añade la clave: la
        // huella de un workspace existente no cambia.
        let (without_experimental, _) = render_config(&workspace(), None, &json!({}));
        assert!(without_experimental.get("experimental").is_none());

        let mut enabled = workspace();
        enabled.experimental_todo = true;
        let (config, _) = render_config(&enabled, None, &global);
        assert_eq!(config["experimental"]["todo"], true);
        assert_eq!(config["experimental"]["artifacts"], true);
    }

    #[test]
    fn writes_the_full_codemode_flag_per_workspace() {
        let (config, _) = render_config(&workspace(), None, &json!({}));
        assert!(config.get("experimental").is_none());

        let mut enabled = workspace();
        enabled.experimental_full_codemode = true;
        let (config, _) = render_config(
            &enabled,
            None,
            &json!({ "experimental": { "artifacts": true } }),
        );
        assert_eq!(config["experimental"]["full_codemode"], true);
        assert_eq!(config["experimental"]["artifacts"], true);
        assert!(config["experimental"].get("todo").is_none());
    }

    #[test]
    fn writes_the_experimental_session_asset_flag_per_workspace() {
        let global = json!({
            "experimental": {
                "artifacts": true
            }
        });

        let (config, _) = render_config(&workspace(), None, &global);
        assert!(config["experimental"].get("session_asset").is_none());
        assert_eq!(config["experimental"]["artifacts"], true);

        let (without_experimental, _) = render_config(&workspace(), None, &json!({}));
        assert!(without_experimental.get("experimental").is_none());

        let mut enabled = workspace();
        enabled.experimental_session_asset = true;
        let (config, _) = render_config(&enabled, None, &global);
        assert_eq!(config["experimental"]["session_asset"], true);
        assert_eq!(config["experimental"]["artifacts"], true);
        assert!(config["experimental"].get("todo").is_none());
        assert!(config["experimental"].get("full_codemode").is_none());
    }

    #[test]
    fn applies_provider_discovery_from_the_frozen_profile() {
        let global = json!({
            "providers": {
                "ollama": {
                    "name": "Ollama",
                    "package": "@ai-sdk/openai-compatible",
                    "discovery": { "path": "/v1/models" }
                },
                "vllm": { "name": "vLLM" },
                "untouched": { "name": "Sin tocar" }
            }
        });
        let lock = ProfileLock {
            provider_discovery: BTreeMap::from([
                ("ollama".into(), ProviderDiscoveryFormat::Openai),
                ("vllm".into(), ProviderDiscoveryFormat::Openrouter),
            ]),
            ..ProfileLock::default()
        };

        let (config, warnings) = render_config(&workspace(), Some(&lock), &global);

        assert!(warnings.is_empty());
        assert_eq!(config["providers"]["ollama"]["name"], "Ollama");
        assert_eq!(
            config["providers"]["ollama"]["discovery"]["format"],
            "openai"
        );
        assert_eq!(
            config["providers"]["ollama"]["discovery"]["path"],
            "/v1/models"
        );
        assert_eq!(
            config["providers"]["vllm"]["discovery"]["format"],
            "openrouter"
        );
        assert!(config["providers"]["untouched"].get("discovery").is_none());
    }

    #[test]
    fn warns_when_discovery_targets_a_missing_provider() {
        let lock = ProfileLock {
            provider_discovery: BTreeMap::from([(
                "fantasma".into(),
                ProviderDiscoveryFormat::Litellm,
            )]),
            ..ProfileLock::default()
        };

        let (config, warnings) = render_config(&workspace(), Some(&lock), &json!({}));

        assert!(config.get("providers").is_none());
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("fantasma"), "{warnings:?}");
    }

    #[test]
    fn lists_sorted_provider_ids_from_the_global_config() {
        let global = json!({ "providers": { "zeta": {}, "alpha": {} } });

        assert_eq!(provider_ids(&global), vec!["alpha", "zeta"]);
        assert!(provider_ids(&json!({})).is_empty());
        assert!(provider_ids(&json!({ "providers": [] })).is_empty());
    }

    #[test]
    fn disables_items_without_removing_them() {
        let global = json!({
            "mcp": {
                "servers": {
                    "alpha": { "type": "local", "command": ["run"] }
                }
            }
        });
        let mut workspace = workspace();
        workspace.disabled_mcps = vec!["alpha".into()];
        workspace.disabled_skills = vec!["testing".into()];

        let (config, _) = render_config(&workspace, None, &global);

        assert_eq!(config["mcp"]["servers"]["alpha"]["disabled"], true);
        assert_eq!(config["skills"], json!([]));
        let permissions = config["permissions"].as_array().unwrap();
        assert!(
            !permissions
                .iter()
                .any(|rule| rule["resource"] == "testing" && rule["effect"] == "allow")
        );
        assert!(
            permissions
                .iter()
                .any(|rule| rule["resource"] == "opencode" && rule["effect"] == "allow")
        );
    }

    #[test]
    fn warns_when_a_selected_mcp_disappears() {
        let mut workspace = workspace();
        workspace.mcp_names = vec!["missing".into()];
        let (config, warnings) = render_config(&workspace, None, &json!({}));
        assert!(config["mcp"]["servers"].as_object().unwrap().is_empty());
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn uses_the_frozen_lock_for_mcps_skills_and_assets() {
        let lock = ProfileLock {
            profile_id: Some("backend".into()),
            profile_version: Some(4),
            repo_profile_revision: Some(4),
            repo_agents_md: Some("repo template".into()),
            subprofile_id: None,
            subprofile_version: None,
            subprofile_agents_md: None,
            frozen_at: 0,
            agents: vec![AssetRef {
                id: "reviewer".into(),
                path: "/tpl/agents/reviewer.md".into(),
                source: "profile".into(),
            }],
            commands: vec![],
            plugins: vec![AssetRef {
                id: "guard".into(),
                path: "/tpl/plugins/guard.ts".into(),
                source: "profile".into(),
            }],
            skills: vec![SkillRef {
                id: "testing".into(),
                path: "/tpl/skills/testing".into(),
            }],
            mcps: BTreeMap::from([(
                "frozen".to_string(),
                json!({
                    "type": "remote",
                    "url": "https://frozen.example",
                    "codemode": false
                }),
            )]),
            models: vec!["frozen/model".into()],
            model: Some("frozen/model".into()),
            tools: Some(json!({ "bash": false })),
            permissions: vec![
                json!({ "action": "edit", "resource": "*", "effect": "deny" }),
                json!({ "action": "execute", "resource": "*", "effect": "deny" }),
            ],
            agent_filters: BTreeMap::new(),
            agents_md: Some("template".into()),
            ..ProfileLock::default()
        };
        let global = json!({
            "mcp": { "servers": { "unused": { "type": "local", "command": ["x"] } } },
            "plugin": ["global-plugin"]
        });

        let (config, warnings) = render_config(&workspace(), Some(&lock), &global);

        assert!(warnings.is_empty());
        assert!(config["mcp"]["servers"].get("frozen").is_some());
        assert_eq!(config["mcp"]["servers"]["frozen"]["codemode"], json!(false));
        assert!(config["mcp"]["servers"].get("unused").is_none());
        assert_eq!(config["model"], "frozen/model");
        assert_eq!(config["tools"]["bash"], false);
        assert_eq!(config["skills"], json!(["/tpl/skills"]));
        assert_eq!(config["plugins"], json!(["/tpl/plugins/guard.ts"]));
        let permissions = config["permissions"].as_array().unwrap();
        assert!(
            permissions
                .iter()
                .any(|rule| rule["action"] == "edit" && rule["effect"] == "deny")
        );
        assert!(permissions.iter().any(|rule| {
            rule["action"] == "execute" && rule["resource"] == "*" && rule["effect"] == "deny"
        }));
    }

    #[test]
    fn plugin_packages_join_the_frozen_plugin_paths() {
        let lock = ProfileLock {
            plugins: vec![AssetRef {
                id: "guard".into(),
                path: "/tpl/plugins/guard.ts".into(),
                source: "profile".into(),
            }],
            plugin_packages: vec!["opencode-notify".into(), "@scope/pkg@1.2.3".into()],
            ..ProfileLock::default()
        };
        let (config, warnings) = render_config(&workspace(), Some(&lock), &json!({}));

        assert!(warnings.is_empty());
        assert_eq!(
            config["plugins"],
            json!([
                "/tpl/plugins/guard.ts",
                "opencode-notify",
                "@scope/pkg@1.2.3"
            ])
        );
    }

    #[test]
    fn agent_filters_deny_the_rest_without_changing_the_base() {
        let mut lock = ProfileLock {
            skills: vec![
                SkillRef {
                    id: "testing".into(),
                    path: "/tpl/skills/testing".into(),
                },
                SkillRef {
                    id: "clean-architecture".into(),
                    path: "/tpl/skills/clean".into(),
                },
            ],
            mcps: BTreeMap::from([
                (
                    "postgres".to_string(),
                    json!({ "type": "local", "command": ["pg"] }),
                ),
                (
                    "context-mode".to_string(),
                    json!({ "type": "local", "command": ["cm"] }),
                ),
            ]),
            ..ProfileLock::default()
        };
        lock.agent_filters = BTreeMap::from([
            (
                "backend".to_string(),
                AgentFilter {
                    skills: Some(vec!["testing".into()]),
                    mcps: Some(vec!["postgres".into()]),
                },
            ),
            (
                "planner".to_string(),
                AgentFilter {
                    skills: Some(vec!["clean-architecture".into()]),
                    mcps: Some(vec![]),
                },
            ),
        ]);

        let (config, _) = render_config(&workspace(), Some(&lock), &json!({}));

        // La base sigue entera en el servidor: no se filtran servidores ni skills.
        assert!(config["mcp"]["servers"].get("postgres").is_some());
        assert!(config["mcp"]["servers"].get("context-mode").is_some());

        let backend = config["agents"]["backend"]["permissions"]
            .as_array()
            .unwrap();
        assert!(backend.iter().any(|rule| {
            rule["action"] == "skill"
                && rule["resource"] == "clean-architecture"
                && rule["effect"] == "deny"
        }));
        assert!(
            !backend
                .iter()
                .any(|rule| { rule["action"] == "skill" && rule["resource"] == "testing" })
        );
        assert!(backend.iter().any(|rule| {
            rule["action"] == "context-mode_*"
                && rule["resource"] == "*"
                && rule["effect"] == "deny"
        }));
        assert!(!backend.iter().any(|rule| rule["action"] == "postgres_*"));

        let planner = config["agents"]["planner"]["permissions"]
            .as_array()
            .unwrap();
        assert!(planner.iter().any(|rule| {
            rule["action"] == "skill" && rule["resource"] == "testing" && rule["effect"] == "deny"
        }));
        assert!(planner.iter().any(|rule| rule["action"] == "postgres_*"));
        assert!(
            planner
                .iter()
                .any(|rule| rule["action"] == "context-mode_*")
        );
    }

    #[test]
    fn default_model_applies_when_the_agent_has_none() {
        let lock = ProfileLock {
            models: vec!["first/model".into(), "second/model".into()],
            ..ProfileLock::default()
        };
        let global = json!({});

        let (config, _) = render_config(&workspace(), Some(&lock), &global);

        assert_eq!(config["model"], "first/model");

        let with_default = ProfileLock {
            model: Some("second/model".into()),
            ..lock
        };
        let (config, _) = render_config(&workspace(), Some(&with_default), &global);
        assert_eq!(config["model"], "second/model");
    }

    #[test]
    fn combined_agents_md_includes_every_layer_in_order() {
        let issue = IssueRef {
            number: 12,
            title: "Login roto".into(),
            url: Some("https://github.com/acme/app/issues/12".into()),
            body: None,
        };
        let text = build_agents_md(AgentsLayers {
            worktree_md: Some("TEMPLATE_MARK"),
            global_md: Some("GLOBAL_MARK"),
            profile_global_md: Some("PROFILE_GLOBAL_MARK"),
            feature_global_md: Some("FEATURE_GLOBAL_MARK"),
            repo_md: Some("REPO_PROFILE_MARK"),
            feature_repo_md: Some("FEATURE_REPO_MARK"),
            subprofile_md: Some("SUBPROFILE_MARK"),
            feature_subprofile_md: Some("FEATURE_SUBPROFILE_MARK"),
            repo_files: &[("AGENTS.md".into(), "CHECKOUT_MARK".into())],
            issue: Some(&issue),
        });

        let global_at = text.find("GLOBAL_MARK").unwrap();
        let profile_global_at = text.find("PROFILE_GLOBAL_MARK").unwrap();
        let feature_global_at = text.find("FEATURE_GLOBAL_MARK").unwrap();
        let template_at = text.find("TEMPLATE_MARK").unwrap();
        let repo_profile_at = text.find("REPO_PROFILE_MARK").unwrap();
        let feature_repo_at = text.find("FEATURE_REPO_MARK").unwrap();
        let subprofile_at = text.find("SUBPROFILE_MARK").unwrap();
        let feature_subprofile_at = text.find("FEATURE_SUBPROFILE_MARK").unwrap();
        let repo_at = text.find("CHECKOUT_MARK").unwrap();
        let issue_at = text.find("Issue #12").unwrap();
        assert!(global_at < profile_global_at && profile_global_at < feature_global_at);
        assert!(feature_global_at < template_at && template_at < repo_at);
        assert!(repo_at < repo_profile_at && repo_profile_at < feature_repo_at);
        assert!(feature_repo_at < subprofile_at && subprofile_at < feature_subprofile_at);
        assert!(feature_subprofile_at < issue_at);
    }

    #[test]
    fn materializes_without_touching_the_global_agents_md() {
        let root = temp_dir("materialize");
        let global_dir = root.join("global");
        let workspace_dir = root.join("ws");
        let profiles_root = root.join("profiles");
        let project = root.join("project");
        for dir in [&global_dir, &workspace_dir, &project] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(global_dir.join("AGENTS.md"), "global original").unwrap();
        fs::write(project.join("AGENTS.md"), "instrucciones del repo").unwrap();

        let config_dir = workspace_dir.join("xdg/opencode");
        fs::create_dir_all(&config_dir).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(global_dir.join("AGENTS.md"), config_dir.join("AGENTS.md"))
            .unwrap();

        let agent_file = profiles_root.join("backend/agents/reviewer.md");
        let plugin_file = profiles_root.join("backend/plugins/guard.ts");
        fs::create_dir_all(agent_file.parent().unwrap()).unwrap();
        fs::create_dir_all(plugin_file.parent().unwrap()).unwrap();
        fs::write(&agent_file, "# reviewer").unwrap();
        fs::write(&plugin_file, "export {}").unwrap();
        let lock = ProfileLock {
            profile_id: Some("backend".into()),
            profile_version: Some(1),
            repo_profile_revision: Some(1),
            repo_agents_md: Some("instrucciones del perfil".into()),
            subprofile_id: None,
            subprofile_version: None,
            subprofile_agents_md: None,
            frozen_at: 0,
            agents: vec![AssetRef {
                id: "reviewer".into(),
                path: agent_file.to_string_lossy().to_string(),
                source: "profile".into(),
            }],
            commands: vec![],
            plugins: vec![AssetRef {
                id: "guard".into(),
                path: plugin_file.to_string_lossy().to_string(),
                source: "profile".into(),
            }],
            skills: vec![],
            mcps: BTreeMap::new(),
            models: vec![],
            model: None,
            tools: None,
            permissions: vec![],
            agent_filters: BTreeMap::new(),
            agents_md: None,
            ..ProfileLock::default()
        };
        profiles::write_lock(&workspace_dir, &lock).unwrap();

        let workspace = Workspace {
            project_path: project.to_string_lossy().to_string(),
            ..workspace()
        };
        let global_config = json!({ "permissions": [] });

        let plan = plan(&workspace, &workspace_dir, &global_dir, &global_config);
        let materialized = write_plan(&workspace, &workspace_dir, &workspace_dir, &plan).unwrap();

        // El AGENTS.md global no se toca, aunque antes fuera un symlink.
        assert_eq!(
            fs::read_to_string(global_dir.join("AGENTS.md")).unwrap(),
            "global original"
        );
        let meta = fs::symlink_metadata(&materialized.agents_path).unwrap();
        assert!(!meta.file_type().is_symlink());
        let combined = fs::read_to_string(&materialized.agents_path).unwrap();
        assert!(combined.contains("global original"));
        assert!(combined.contains("instrucciones del perfil"));
        assert!(combined.contains("instrucciones del repo"));

        assert!(config_dir.join("agents/reviewer.md").is_file());
        assert!(config_dir.join("plugins/guard.ts").is_file());
        let config: Value =
            serde_json::from_str(&fs::read_to_string(&materialized.config_path).unwrap()).unwrap();
        assert!(config["mcp"]["servers"].is_object());
        fs::remove_dir_all(root).ok();
    }
}
