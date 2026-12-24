//! Catálogo de skills: fuentes Git persistentes, escaneo de `SKILL.md` e
//! instalación en la biblioteca global de opencode.
//!
//! Seguridad: el repo solo se lee y se clona en superficial; jamás se ejecuta
//! nada suyo. Se rechazan rutas absolutas, `..`, enlaces simbólicos y ficheros
//! fuera de la carpeta de la skill, y se limitan tamaño, número de ficheros y
//! tiempo del clon. El temporal se borra siempre.

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::State;
use walkdir::WalkDir;

use crate::library::parse_frontmatter;
use crate::process::execute;
use crate::state::AppState;

const STORE_FILE: &str = "skill-catalogs.json";
/// v2 sustituye la fuente `openai/skills` (deprecada) por `openai/plugins`.
const STORE_VERSION: u32 = 2;
/// Subcarpeta de `openai/plugins` donde viven las skills: `plugins/<plugin>/skills/<skill>`.
const PLUGINS_SUBPATH: &str = "plugins";
const MAX_SOURCES: usize = 50;
const MAX_SOURCE_NAME: usize = 120;
const MAX_SCAN_DEPTH: usize = 4;
const MAX_SKILL_MD_BYTES: u64 = 512 * 1024;
const MAX_SKILL_FILES: usize = 500;
const MAX_SKILL_BYTES: u64 = 8 * 1024 * 1024;
const MAX_DESCRIPTION_CHARS: usize = 600;
const CLONE_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCatalogSource {
    pub id: String,
    pub name: String,
    /// `owner/repo` o URL git (https/git@). No se admiten rutas locales.
    pub repo: String,
    #[serde(default)]
    pub subpath: Option<String>,
    /// Segundos desde epoch.
    #[serde(default)]
    pub added_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSkill {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Ruta relativa dentro del repo (carpeta que contiene `SKILL.md`).
    pub subpath: String,
    pub source_id: String,
    pub repo: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogInstallResult {
    pub id: String,
    /// `installed`, `overwritten`, `skipped` o `error`.
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SourceStore {
    version: u32,
    sources: Vec<SkillCatalogSource>,
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Fuentes que se siembran en la primera lectura del store.
///
/// `openai/skills` está deprecado: sus skills viven ahora dentro de plugins
/// (`plugins/<plugin>/skills/<skill>`), de ahí la subcarpeta. Escanear ese repo
/// entero no encuentra nada porque las carpetas quedan a cinco niveles.
fn default_sources() -> Vec<SkillCatalogSource> {
    let now = now_seconds();
    [
        (
            "openai-plugins",
            "OpenAI Plugins",
            "openai/plugins",
            Some(PLUGINS_SUBPATH),
        ),
        ("anthropics", "Anthropic Skills", "anthropics/skills", None),
        ("cloudflare", "Cloudflare Skills", "cloudflare/skills", None),
    ]
    .into_iter()
    .map(|(id, name, repo, subpath)| SkillCatalogSource {
        id: id.into(),
        name: name.into(),
        repo: repo.into(),
        subpath: subpath.map(str::to_string),
        added_at: now,
    })
    .collect()
}

/// Id de fuente libre a partir de una base (`openai-plugins`, `openai-plugins-2`…).
fn free_source_id(base: &str, sources: &[SkillCatalogSource]) -> String {
    let used: HashSet<&str> = sources.iter().map(|source| source.id.as_str()).collect();
    if !used.contains(base) {
        return base.to_string();
    }
    let mut suffix = 2;
    loop {
        let candidate = format!("{base}-{suffix}");
        if !used.contains(candidate.as_str()) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Cambia la fuente por defecto retirada (`openai/skills`) por la de plugins en
/// el sitio que ocupaba, conservando el resto de fuentes tal cual.
fn migrate_legacy_default_sources(sources: &mut Vec<SkillCatalogSource>) {
    let Some(index) = sources.iter().position(|source| {
        source.repo.eq_ignore_ascii_case("openai/skills") && source.subpath.is_none()
    }) else {
        return;
    };
    let added_at = sources[index].added_at;
    sources.remove(index);
    let duplicated = sources.iter().any(|source| {
        source.repo.eq_ignore_ascii_case("openai/plugins")
            && source.subpath.as_deref() == Some(PLUGINS_SUBPATH)
    });
    if duplicated {
        return;
    }
    let id = free_source_id("openai-plugins", sources);
    sources.insert(
        index.min(sources.len()),
        SkillCatalogSource {
            id,
            name: "OpenAI Plugins".into(),
            repo: "openai/plugins".into(),
            subpath: Some(PLUGINS_SUBPATH.into()),
            added_at,
        },
    );
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && !id.starts_with('.')
        && id != "."
        && id != ".."
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

fn allowed_repo_segment(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

fn normalize_repo(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    let value = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    if value.is_empty() {
        return Err("El repositorio está vacío.".into());
    }
    if value.starts_with('-') || value.contains("..") {
        return Err("El repositorio no puede empezar por «-» ni contener «..».".into());
    }
    if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("El repositorio no puede contener espacios ni caracteres de control.".into());
    }
    if value.starts_with("https://") || value.starts_with("http://") || value.starts_with("git@") {
        validate_clone_url(value)?;
        return Ok(value.to_string());
    }
    let mut parts = value.split('/');
    let owner = parts.next().unwrap_or_default();
    let repo = parts.next().unwrap_or_default();
    if parts.next().is_some() || !allowed_repo_segment(owner) || !allowed_repo_segment(repo) {
        return Err("El repositorio debe ser owner/repo o una URL git válida.".into());
    }
    Ok(format!("{owner}/{repo}"))
}

/// Valida URLs http(s) y hosts ssh literales: sin credenciales ni destinos
/// loopback/privados. `owner/repo` no pasa por aquí.
fn validate_clone_url(url: &str) -> Result<(), String> {
    if url.starts_with("https://") || url.starts_with("http://") {
        crate::catalog_http::normalize_url(url).map(|_| ())
    } else if let Some(rest) = url.strip_prefix("git@") {
        let host = rest.split([':', '/']).next().unwrap_or_default();
        crate::catalog_http::ensure_public_host_literal(host)
    } else {
        Err("La URL del repositorio debe ser http(s) o git@host:owner/repo.".into())
    }
}

fn repo_url(repo: &str) -> Result<String, String> {
    let normalized = normalize_repo(repo)?;
    if normalized.starts_with("https://")
        || normalized.starts_with("http://")
        || normalized.starts_with("git@")
    {
        Ok(normalized)
    } else {
        Ok(format!("https://github.com/{normalized}.git"))
    }
}

fn normalize_subpath(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let value = raw.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.starts_with('/') || value.ends_with('/') || value.contains('\\') {
        return Err("La subcarpeta debe ser relativa y usar «/» como separador.".into());
    }
    if value.chars().any(|c| c.is_control()) {
        return Err("La subcarpeta lleva caracteres de control.".into());
    }
    for component in Path::new(value).components() {
        if !matches!(component, Component::Normal(_)) {
            return Err("La subcarpeta no puede contener «..» ni componentes especiales.".into());
        }
    }
    Ok(Some(value.to_string()))
}

fn validate_source(source: &SkillCatalogSource) -> Result<(), String> {
    if !is_safe_id(&source.id) {
        return Err(format!("Id de fuente no válido: «{}».", source.id));
    }
    let name = source.name.trim();
    if name.is_empty() || name.chars().count() > MAX_SOURCE_NAME {
        return Err("El nombre de la fuente debe tener entre 1 y 120 caracteres.".into());
    }
    normalize_repo(&source.repo)?;
    normalize_subpath(source.subpath.as_deref())?;
    Ok(())
}

fn validate_sources(sources: &[SkillCatalogSource]) -> Result<(), String> {
    if sources.len() > MAX_SOURCES {
        return Err(format!(
            "El catálogo admite como máximo {MAX_SOURCES} fuentes."
        ));
    }
    let mut ids = HashSet::new();
    let mut repos = HashSet::new();
    for source in sources {
        validate_source(source)?;
        if !ids.insert(source.id.clone()) {
            return Err(format!("Hay dos fuentes con el id «{}».", source.id));
        }
        let key = format!(
            "{}|{}",
            source.repo.to_lowercase(),
            source.subpath.as_deref().unwrap_or_default().to_lowercase()
        );
        if !repos.insert(key) {
            return Err(format!(
                "El repositorio «{}» ya está en el catálogo con esa subcarpeta.",
                source.repo
            ));
        }
    }
    Ok(())
}

pub fn load_sources(data_dir: &Path) -> Result<Vec<SkillCatalogSource>, String> {
    let path = data_dir.join(STORE_FILE);
    if !path.exists() {
        let sources = default_sources();
        write_sources(data_dir, &sources)?;
        return Ok(sources);
    }
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
    let store: SourceStore = serde_json::from_str(&raw)
        .map_err(|error| format!("El catálogo de skills no es válido: {error}"))?;
    let mut sources = store.sources;
    if store.version < STORE_VERSION {
        migrate_legacy_default_sources(&mut sources);
        write_sources(data_dir, &sources)?;
        return Ok(sources);
    }
    validate_sources(&sources)?;
    Ok(sources)
}

fn write_sources(data_dir: &Path, sources: &[SkillCatalogSource]) -> Result<(), String> {
    validate_sources(sources)?;
    let store = SourceStore {
        version: STORE_VERSION,
        sources: sources.to_vec(),
    };
    crate::store::write_json(data_dir, STORE_FILE, &store)
}

pub fn save_sources(
    data_dir: &Path,
    sources: &[SkillCatalogSource],
) -> Result<Vec<SkillCatalogSource>, String> {
    write_sources(data_dir, sources)?;
    Ok(sources.to_vec())
}

/// Estructura temporal que borra su carpeta al salir, también si hay error.
struct TempCheckout(PathBuf);

impl TempCheckout {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!(
            "opentemplates-skill-catalog-{}",
            uuid::Uuid::new_v4()
        )))
    }
}

impl Drop for TempCheckout {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn clone_repo(url: &str, destination: &Path) -> Result<(), String> {
    if url.starts_with("https://") || url.starts_with("http://") || url.starts_with("git@") {
        validate_clone_url(url)?;
    }
    let mut command = Command::new("git");
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("clone")
        .arg("--quiet")
        .arg("--depth")
        .arg("1")
        .arg("--single-branch")
        .arg("--no-tags")
        .arg("--recurse-submodules=no")
        .arg("--")
        .arg(url)
        .arg(destination);
    let output = execute(command, "git clone", CLONE_TIMEOUT)?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let detail = stderr.trim();
    Err(if detail.is_empty() {
        format!("No se pudo clonar {url}.")
    } else {
        format!("No se pudo clonar {url}: {}", truncate(detail, 800))
    })
}

fn truncate(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        return value.to_string();
    }
    value.chars().take(limit).collect::<String>() + "…"
}

fn resolve_scan_root(checkout: &Path, source: &SkillCatalogSource) -> Result<PathBuf, String> {
    let root = checkout
        .canonicalize()
        .map_err(|error| format!("No se pudo abrir el clon temporal: {error}"))?;
    let target = match normalize_subpath(source.subpath.as_deref())? {
        Some(subpath) => root.join(subpath),
        None => root.clone(),
    };
    if !target.is_dir() {
        return Err(match source.subpath.as_deref() {
            Some(subpath) => format!("La subcarpeta «{subpath}» no existe en el repo."),
            None => "El repo clonado no tiene la carpeta esperada.".into(),
        });
    }
    let canonical = target
        .canonicalize()
        .map_err(|error| format!("No se pudo abrir la subcarpeta: {error}"))?;
    if !canonical.starts_with(&root) {
        return Err("La subcarpeta se sale del repo clonado.".into());
    }
    Ok(canonical)
}

fn visible_entry(entry: &walkdir::DirEntry) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    let name = entry.file_name().to_string_lossy();
    !(name.starts_with('.') || name == "node_modules" || name == "target")
}

fn relative_subpath(parent: &Path, root: &Path) -> Option<String> {
    let relative = parent.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for component in relative.components() {
        let Component::Normal(value) = component else {
            return None;
        };
        parts.push(value.to_str()?.to_string());
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn read_frontmatter(path: &Path, fallback: &str) -> (String, String) {
    let Ok(metadata) = fs::metadata(path) else {
        return (fallback.to_string(), String::new());
    };
    if metadata.len() > MAX_SKILL_MD_BYTES {
        return (fallback.to_string(), String::new());
    }
    let text = fs::read_to_string(path).unwrap_or_default();
    let (name, description) = parse_frontmatter(&text);
    let name = name
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| fallback.to_string());
    let description = truncate(
        description.unwrap_or_default().trim(),
        MAX_DESCRIPTION_CHARS,
    );
    (truncate(name.trim(), 160), description)
}

/// Escanea una copia ya clonada. Separado para probar sin red.
fn scan_checkout(
    root: &Path,
    source: &SkillCatalogSource,
    skills_root: &Path,
) -> Result<Vec<CatalogSkill>, String> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for entry in WalkDir::new(root)
        .max_depth(MAX_SCAN_DEPTH)
        .follow_links(false)
        .into_iter()
        .filter_entry(visible_entry)
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() || entry.file_name() != "SKILL.md" {
            continue;
        }
        let Some(parent) = entry.path().parent() else {
            continue;
        };
        let Some(subpath) = relative_subpath(parent, root) else {
            // `SKILL.md` en la raíz del repo: no se instala el repo entero.
            continue;
        };
        let Some(id) = parent.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !is_safe_id(id) || !seen.insert(id.to_string()) {
            continue;
        }
        let (name, description) = read_frontmatter(entry.path(), id);
        found.push(CatalogSkill {
            id: id.to_string(),
            name,
            description,
            subpath,
            source_id: source.id.clone(),
            repo: source.repo.clone(),
            installed: skills_root.join(id).is_dir(),
        });
    }
    found.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(found)
}

fn global_skills_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config/opencode/skills")
}

pub fn scan_source(source: &SkillCatalogSource) -> Result<Vec<CatalogSkill>, String> {
    validate_source(source)?;
    let checkout = TempCheckout::new();
    clone_repo(&repo_url(&source.repo)?, &checkout.0)?;
    let root = resolve_scan_root(&checkout.0, source)?;
    scan_checkout(&root, source, &global_skills_dir())
}

fn copy_skill(source: &Path, destination: &Path, overwrite: bool) -> Result<(), String> {
    let Some(id) = destination.file_name().and_then(|name| name.to_str()) else {
        return Err("La carpeta destino no tiene un id válido.".into());
    };
    let parent = destination
        .parent()
        .ok_or_else(|| "La carpeta destino no tiene padre.".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("No se pudo crear {}: {error}", parent.display()))?;
    let temp = parent.join(format!(".{id}.tmp-{}", uuid::Uuid::new_v4()));
    let result = (|| -> Result<(), String> {
        fs::create_dir_all(&temp)
            .map_err(|error| format!("No se pudo crear {}: {error}", temp.display()))?;
        let mut files = 0usize;
        let mut bytes = 0u64;
        for entry in WalkDir::new(source).follow_links(false).into_iter() {
            let entry = entry.map_err(|error| format!("No se pudo recorrer la skill: {error}"))?;
            let relative = entry
                .path()
                .strip_prefix(source)
                .map_err(|_| "Un fichero se sale de la carpeta de la skill.".to_string())?;
            let target = temp.join(relative);
            if entry.file_type().is_symlink() {
                return Err(format!(
                    "La skill contiene un enlace simbólico ({}); no se instala.",
                    relative.display()
                ));
            }
            if entry.file_type().is_dir() {
                fs::create_dir_all(&target)
                    .map_err(|error| format!("No se pudo crear {}: {error}", target.display()))?;
                continue;
            }
            if !entry.file_type().is_file() {
                return Err(format!(
                    "La skill contiene un tipo de fichero no admitido ({}).",
                    relative.display()
                ));
            }
            files += 1;
            if files > MAX_SKILL_FILES {
                return Err(format!(
                    "La skill pasa de {MAX_SKILL_FILES} ficheros y no se instala."
                ));
            }
            let metadata = entry
                .metadata()
                .map_err(|error| format!("No se pudo leer {}: {error}", relative.display()))?;
            bytes += metadata.len();
            if bytes > MAX_SKILL_BYTES {
                return Err(format!(
                    "La skill pasa de {} MB y no se instala.",
                    MAX_SKILL_BYTES / (1024 * 1024)
                ));
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("No se pudo crear {}: {error}", parent.display()))?;
            }
            fs::copy(entry.path(), &target)
                .map_err(|error| format!("No se pudo copiar {}: {error}", relative.display()))?;
        }
        if overwrite && destination.exists() {
            let metadata = fs::symlink_metadata(destination).map_err(|error| {
                format!("No se pudo inspeccionar {}: {error}", destination.display())
            })?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                fs::remove_file(destination)
            } else {
                fs::remove_dir_all(destination)
            }
            .map_err(|error| format!("No se pudo reemplazar {}: {error}", destination.display()))?;
        }
        fs::rename(&temp, destination).map_err(|error| {
            format!(
                "No se pudo mover la skill a {}: {error}",
                destination.display()
            )
        })
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    result
}

fn install_one(
    repo_root: &Path,
    raw_subpath: &str,
    policy: &str,
    skills_root: &Path,
) -> CatalogInstallResult {
    let id_hint = Path::new(raw_subpath)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(raw_subpath)
        .to_string();
    let error = |message: String| CatalogInstallResult {
        id: id_hint.clone(),
        status: "error".into(),
        path: None,
        message: Some(message),
    };
    let subpath = match normalize_subpath(Some(raw_subpath)) {
        Ok(Some(subpath)) => subpath,
        Ok(None) => return error("Falta la carpeta de la skill.".into()),
        Err(message) => return error(message),
    };
    let source = repo_root.join(&subpath);
    let canonical = match source.canonicalize() {
        Ok(path) => path,
        Err(err) => {
            return error(format!("No se encontró «{subpath}» en el repo: {err}"));
        }
    };
    if !canonical.starts_with(repo_root) {
        return error("La carpeta de la skill se sale del repo.".into());
    }
    if !canonical.is_dir() {
        return error(format!("«{subpath}» no es una carpeta."));
    }
    if !canonical.join("SKILL.md").is_file() {
        return error(format!("«{subpath}» no contiene SKILL.md."));
    }
    let Some(id) = canonical.file_name().and_then(|name| name.to_str()) else {
        return error("La carpeta de la skill no tiene un nombre válido.".into());
    };
    if !is_safe_id(id) {
        return error(format!("El id «{id}» no es seguro como carpeta destino."));
    }
    let destination = skills_root.join(id);
    let existed = destination.exists();
    if existed && policy == "skip" {
        return CatalogInstallResult {
            id: id.to_string(),
            status: "skipped".into(),
            path: Some(destination.to_string_lossy().to_string()),
            message: None,
        };
    }
    if let Err(message) = copy_skill(&canonical, &destination, existed) {
        return error(message);
    }
    CatalogInstallResult {
        id: id.to_string(),
        status: if existed { "overwritten" } else { "installed" }.into(),
        path: Some(destination.to_string_lossy().to_string()),
        message: None,
    }
}

/// Instala desde una copia ya clonada. Separado para probar sin red.
fn install_from_checkout(
    repo_root: &Path,
    subpaths: &[String],
    policy: &str,
    skills_root: &Path,
) -> Result<Vec<CatalogInstallResult>, String> {
    if !matches!(policy, "skip" | "overwrite") {
        return Err("La política debe ser «skip» u «overwrite».".into());
    }
    fs::create_dir_all(skills_root)
        .map_err(|error| format!("No se pudo crear {}: {error}", skills_root.display()))?;
    Ok(subpaths
        .iter()
        .map(|subpath| install_one(repo_root, subpath, policy, skills_root))
        .collect())
}

pub fn install_source(
    source: &SkillCatalogSource,
    subpaths: &[String],
    policy: &str,
) -> Result<Vec<CatalogInstallResult>, String> {
    validate_source(source)?;
    if subpaths.is_empty() {
        return Ok(Vec::new());
    }
    let checkout = TempCheckout::new();
    clone_repo(&repo_url(&source.repo)?, &checkout.0)?;
    let root = resolve_scan_root(&checkout.0, source)?;
    install_from_checkout(&root, subpaths, policy, &global_skills_dir())
}

#[tauri::command]
pub fn skill_catalog_sources(
    state: State<'_, AppState>,
) -> Result<Vec<SkillCatalogSource>, String> {
    load_sources(&state.data_dir)
}

#[tauri::command]
pub fn save_skill_catalog_sources(
    state: State<'_, AppState>,
    sources: Vec<SkillCatalogSource>,
) -> Result<Vec<SkillCatalogSource>, String> {
    save_sources(&state.data_dir, &sources)
}

#[tauri::command]
pub fn restore_skill_catalog_sources(
    state: State<'_, AppState>,
) -> Result<Vec<SkillCatalogSource>, String> {
    let sources = default_sources();
    save_sources(&state.data_dir, &sources)
}

#[tauri::command]
pub fn skill_catalog_scan(source: SkillCatalogSource) -> Result<Vec<CatalogSkill>, String> {
    scan_source(&source)
}

#[tauri::command]
pub fn skill_catalog_install(
    source: SkillCatalogSource,
    subpaths: Vec<String>,
    policy: String,
) -> Result<Vec<CatalogInstallResult>, String> {
    install_source(&source, &subpaths, &policy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "opentemplates-catalogo-{label}-{}",
            uuid::Uuid::new_v4()
        ))
    }

    fn source(subpath: Option<&str>) -> SkillCatalogSource {
        SkillCatalogSource {
            id: "fixture".into(),
            name: "Fixture".into(),
            repo: "owner/repo".into(),
            subpath: subpath.map(str::to_string),
            added_at: 1,
        }
    }

    /// Repo local con dos skills, una sin frontmatter y una subcarpeta ajena.
    fn fixture_repo() -> PathBuf {
        let root = temp_root("fixture");
        let skill_a = root.join("skills/alpha");
        let skill_b = root.join("skills/beta");
        fs::create_dir_all(&skill_a).unwrap();
        fs::create_dir_all(&skill_b).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(
            skill_a.join("SKILL.md"),
            "---\nname: Alpha\ndescription: \"Primera skill\"\n---\n# Alpha\n",
        )
        .unwrap();
        fs::write(skill_b.join("SKILL.md"), "# Sin frontmatter\n").unwrap();
        fs::write(skill_b.join("notes.txt"), "notas").unwrap();
        fs::write(root.join("docs/readme.md"), "hola").unwrap();
        root
    }

    fn run_git(dir: &Path, args: &[&str]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn clona_un_repo_git_local_y_borra_el_temporal() {
        let repo = fixture_repo();
        run_git(&repo, &["init", "-q"]);
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-q", "-m", "fixture"]);

        let checkout = TempCheckout::new();
        let checkout_path = checkout.0.clone();
        clone_repo(repo.to_str().unwrap(), &checkout.0).unwrap();
        let skills_root = temp_root("skills-clon");
        let found = scan_checkout(&checkout.0, &source(None), &skills_root).unwrap();
        assert!(found.iter().any(|skill| skill.id == "alpha"));
        drop(checkout);
        assert!(!checkout_path.exists(), "el temporal debe borrarse");

        fs::remove_dir_all(&repo).ok();
        fs::remove_dir_all(&skills_root).ok();
    }

    #[test]
    fn las_fuentes_por_defecto_se_siembran_en_la_primera_lectura() {
        let dir = temp_root("fuentes");
        let sources = load_sources(&dir).unwrap();
        assert_eq!(sources.len(), 3);
        assert_eq!(sources[0].repo, "openai/plugins");
        assert_eq!(sources[0].subpath.as_deref(), Some("plugins"));
        assert!(sources.iter().all(|source| source.repo != "openai/skills"));
        assert!(dir.join(STORE_FILE).exists());
        // Segunda lectura: no duplica ni reescribe las añadidas.
        let mut custom = sources.clone();
        custom.push(SkillCatalogSource {
            id: "mia".into(),
            name: "Mía".into(),
            repo: "yo/skills".into(),
            subpath: Some("skills".into()),
            added_at: 2,
        });
        save_sources(&dir, &custom).unwrap();
        assert_eq!(load_sources(&dir).unwrap().len(), 4);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn migra_la_fuente_openai_deprecada_sin_tocar_el_resto() {
        let dir = temp_root("migracion");
        let legacy = SourceStore {
            version: 1,
            sources: vec![
                SkillCatalogSource {
                    id: "openai".into(),
                    name: "OpenAI Skills".into(),
                    repo: "openai/skills".into(),
                    subpath: None,
                    added_at: 1,
                },
                SkillCatalogSource {
                    id: "anthropics".into(),
                    name: "Anthropic Skills".into(),
                    repo: "anthropics/skills".into(),
                    subpath: None,
                    added_at: 1,
                },
                SkillCatalogSource {
                    id: "mia".into(),
                    name: "Mía".into(),
                    repo: "yo/skills".into(),
                    subpath: None,
                    added_at: 2,
                },
            ],
        };
        crate::store::write_json(&dir, STORE_FILE, &legacy).unwrap();

        let sources = load_sources(&dir).unwrap();
        assert_eq!(sources.len(), 3);
        assert!(sources.iter().all(|source| source.repo != "openai/skills"));
        assert_eq!(sources[0].repo, "openai/plugins");
        assert_eq!(sources[0].subpath.as_deref(), Some("plugins"));
        assert_eq!(sources[0].added_at, 1, "conserva la antigüedad del sitio");
        assert_eq!(sources[1].id, "anthropics");
        assert_eq!(sources[2].id, "mia");
        // Ya migrado en disco: la segunda lectura no vuelve a añadir nada.
        assert_eq!(load_sources(&dir).unwrap(), sources);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn respeta_openai_si_el_usuario_le_puso_subcarpeta() {
        // Si el usuario ya apuntó `openai/skills` a una subcarpeta, se respeta.
        let dir = temp_root("migracion-subcarpeta");
        let store = SourceStore {
            version: 1,
            sources: vec![SkillCatalogSource {
                id: "openai".into(),
                name: "OpenAI Skills".into(),
                repo: "openai/skills".into(),
                subpath: Some("skills/.curated".into()),
                added_at: 1,
            }],
        };
        crate::store::write_json(&dir, STORE_FILE, &store).unwrap();
        let sources = load_sources(&dir).unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].repo, "openai/skills");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn valida_repos_y_subcarpetas() {
        assert_eq!(normalize_repo("openai/skills/").unwrap(), "openai/skills");
        assert_eq!(
            normalize_repo("https://github.com/openai/skills.git").unwrap(),
            "https://github.com/openai/skills"
        );
        assert!(normalize_repo("file:///tmp/repo").is_err());
        assert!(normalize_repo("-oops").is_err());
        assert!(normalize_repo("owner/repo/extra").is_err());
        assert!(normalize_repo("http://127.0.0.1/owner/repo").is_err());
        assert!(normalize_repo("http://localhost:3000/owner/repo").is_err());
        assert!(normalize_repo("http://10.0.0.5/owner/repo").is_err());
        assert!(normalize_repo("https://[::1]/owner/repo").is_err());
        assert!(normalize_repo("https://user:pass@github.com/owner/repo").is_err());
        assert!(normalize_repo("git@127.0.0.1:owner/repo").is_err());
        assert_eq!(
            normalize_repo("git@github.com:owner/repo").unwrap(),
            "git@github.com:owner/repo"
        );
        assert_eq!(
            normalize_subpath(Some("skills/alpha")).unwrap(),
            Some("skills/alpha".into())
        );
        assert!(normalize_subpath(Some("../fuera")).is_err());
        assert!(normalize_subpath(Some("/absoluta")).is_err());
        assert!(normalize_subpath(Some("a\\b")).is_err());
    }

    #[test]
    fn escanea_skills_y_marca_instaladas() {
        let repo = fixture_repo();
        let skills_root = temp_root("skills-instaladas");
        fs::create_dir_all(skills_root.join("alpha")).unwrap();
        let found = scan_checkout(&repo, &source(None), &skills_root).unwrap();
        assert_eq!(found.len(), 2);
        let alpha = found.iter().find(|skill| skill.id == "alpha").unwrap();
        assert_eq!(alpha.name, "Alpha");
        assert_eq!(alpha.description, "Primera skill");
        assert_eq!(alpha.subpath, "skills/alpha");
        assert!(alpha.installed);
        let beta = found.iter().find(|skill| skill.id == "beta").unwrap();
        assert_eq!(beta.name, "beta");
        assert!(beta.description.is_empty());
        assert!(!beta.installed);
        fs::remove_dir_all(&repo).ok();
        fs::remove_dir_all(&skills_root).ok();
    }

    #[test]
    fn instala_omite_y_sobrescribe() {
        let repo = fixture_repo();
        let skills_root = temp_root("instala");
        let found = scan_checkout(&repo, &source(None), &skills_root).unwrap();
        let alpha = found.iter().find(|skill| skill.id == "alpha").unwrap();

        let first = install_from_checkout(
            &repo,
            std::slice::from_ref(&alpha.subpath),
            "skip",
            &skills_root,
        )
        .unwrap();
        assert_eq!(first[0].status, "installed");
        assert!(skills_root.join("alpha/SKILL.md").exists());

        let again = install_from_checkout(
            &repo,
            std::slice::from_ref(&alpha.subpath),
            "skip",
            &skills_root,
        )
        .unwrap();
        assert_eq!(again[0].status, "skipped");

        fs::write(skills_root.join("alpha/notas.txt"), "viejo").unwrap();
        let overwrite = install_from_checkout(
            &repo,
            std::slice::from_ref(&alpha.subpath),
            "overwrite",
            &skills_root,
        )
        .unwrap();
        assert_eq!(overwrite[0].status, "overwritten");
        assert!(!skills_root.join("alpha/notas.txt").exists());

        fs::remove_dir_all(&repo).ok();
        fs::remove_dir_all(&skills_root).ok();
    }

    #[test]
    fn rechaza_rutas_fuera_del_repo_y_symlinks() {
        let repo = fixture_repo();
        let skills_root = temp_root("traversal");
        let results = install_from_checkout(
            &repo,
            &["../fuera".to_string(), "/etc".to_string()],
            "skip",
            &skills_root,
        )
        .unwrap();
        assert!(results.iter().all(|result| result.status == "error"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let skill = repo.join("skills/gamma");
            fs::create_dir_all(&skill).unwrap();
            fs::write(skill.join("SKILL.md"), "# Gamma\n").unwrap();
            symlink("/etc/passwd", skill.join("secreto")).unwrap();
            let result =
                install_from_checkout(&repo, &["skills/gamma".to_string()], "skip", &skills_root)
                    .unwrap();
            assert_eq!(result[0].status, "error");
            assert!(!skills_root.join("gamma").exists());
        }

        fs::remove_dir_all(&repo).ok();
        fs::remove_dir_all(&skills_root).ok();
    }

    #[test]
    fn reinstalar_una_skill_inexistente_es_un_error_por_skill() {
        let repo = fixture_repo();
        let skills_root = temp_root("inexistente");
        let results = install_from_checkout(
            &repo,
            &["skills/no-existe".to_string()],
            "skip",
            &skills_root,
        )
        .unwrap();
        assert_eq!(results[0].status, "error");
        fs::remove_dir_all(&repo).ok();
        fs::remove_dir_all(&skills_root).ok();
    }
}
