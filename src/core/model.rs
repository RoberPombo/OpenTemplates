use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Skill de la biblioteca global o de un template, con su ruta concreta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillRef {
    pub id: String,
    pub path: String,
}

/// Agente, comando o plugin resuelto a un fichero concreto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetRef {
    pub id: String,
    pub path: String,
    /// `global` o `template`.
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkspaceMode {
    /// Workspace suelto sobre una carpeta, como en la v1.
    #[default]
    Adhoc,
    /// Checkout principal del repo.
    Principal,
    /// Worktree creado por la app.
    Worktree,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRef {
    pub number: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub url: Option<String>,
    /// Cuerpo saneado y recortado al elegir el issue. Opcional para no romper
    /// los registros antiguos.
    #[serde(default)]
    pub body: Option<String>,
}

/// Issue abierto de GitHub tal como lo devuelve `gh issue list` para el alta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubIssue {
    pub number: u64,
    pub title: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub body: String,
    /// `true` si el cuerpo original superaba el tope y se recortó.
    #[serde(default)]
    pub body_truncated: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub repo_id: Option<String>,
    /// Carpeta de trabajo (`cwd` del servidor).
    pub project_path: String,
    #[serde(default)]
    pub mode: WorkspaceMode,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub worktree_path: Option<String>,
    #[serde(default, alias = "templateId")]
    pub profile_id: Option<String>,
    #[serde(default, alias = "templateVersion")]
    pub profile_version: Option<u32>,
    #[serde(default)]
    pub issue: Option<IssueRef>,
    #[serde(default)]
    pub mcp_names: Vec<String>,
    /// MCPs seleccionados que no se cargan en el servidor (fuera del contexto).
    #[serde(default)]
    pub disabled_mcps: Vec<String>,
    #[serde(default)]
    pub skills: Vec<SkillRef>,
    /// Skills seleccionadas que no se cargan en el servidor (fuera del contexto).
    #[serde(default)]
    pub disabled_skills: Vec<String>,
    #[serde(default)]
    pub agents: Vec<AssetRef>,
    #[serde(default)]
    pub commands: Vec<AssetRef>,
    #[serde(default)]
    pub plugins: Vec<AssetRef>,
    #[serde(default)]
    pub model: Option<String>,
    /// Modelos que ofrece el selector del chat (congelados del template).
    #[serde(default)]
    pub models: Vec<String>,
    /// Base guardada con la que se creó el worktree (p. ej. `origin/main` o
    /// `main`). `None` en workspaces antiguos o no-worktree. Se usa para
    /// recrear la rama al reparar un worktree `missing`.
    #[serde(default)]
    pub base_branch: Option<String>,
    /// Activa la herramienta experimental `todowrite` del servidor
    /// (`experimental.todo` en la config generada). Apagado por defecto.
    #[serde(default)]
    pub experimental_todo: bool,
    /// Activa `experimental.full_codemode`: mete `read`, `edit`, `shell`, etc.
    /// en el catálogo de Code Mode. Work in progress de opencode; apagado por
    /// defecto.
    #[serde(default)]
    pub experimental_full_codemode: bool,
    /// Activa el índice experimental de assets de sesión
    /// (`experimental.session_asset` en la config generada). Apagado por
    /// defecto.
    #[serde(default)]
    pub experimental_session_asset: bool,
    /// Huella del contexto materializado que usa el workspace. `None` hasta que
    /// se materializa por primera vez (workspaces migrados desde el modelo anterior).
    #[serde(default)]
    pub context_hash: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
    /// Solo en memoria: la carpeta del workspace ya no existe.
    #[serde(skip)]
    pub missing: bool,
    /// Solo en memoria: el perfil del repo tiene una revisión más nueva que la
    /// congelada en `profile.lock.json`.
    #[serde(skip)]
    pub profile_pending: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapEntry {
    pub path: String,
    /// `auto`, `copy`, `link` o `clone`.
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Repo {
    pub id: String,
    pub name: String,
    /// Ruta canónica del checkout principal (`git rev-parse --show-toplevel`).
    pub path: String,
    #[serde(default)]
    pub remote: Option<String>,
    /// `github`, `gitlab`, `other` o `none`.
    #[serde(default)]
    pub provider: String,
    #[serde(default = "default_main_branch")]
    pub main_branch: String,
    /// Perfil del repo: catálogo de MCPs, skills y plugins, capa AGENTS.md y
    /// agentes disponibles. Es la base de todos los worktrees del repo.
    #[serde(default, alias = "profileId")]
    pub profile_id: Option<String>,
    /// Ficheros/dirs ignorados que se traen al worktree de una feature.
    #[serde(default)]
    pub bootstrap: Vec<BootstrapEntry>,
    pub created_at: u64,
    pub updated_at: u64,
}

fn default_main_branch() -> String {
    "main".into()
}

/// Recorte por agente de lo que ve el modelo. La base del contexto sigue
/// cargando todas las skills y MCPs en el servidor; el agente deniega los que no
/// le tocan. Así un mismo contexto sirve a varios roles sin abrir más servidores.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentFilter {
    /// `None` = hereda todas las skills de la base.
    #[serde(default)]
    pub skills: Option<Vec<String>>,
    /// `None` = hereda todos los MCPs de la base.
    #[serde(default)]
    pub mcps: Option<Vec<String>>,
}

/// Política de modelos por agente y por tipo de paso. No entra en la huella:
/// es política de la app y se aplica sin levantar otro contexto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPolicy {
    #[serde(default)]
    pub agents: BTreeMap<String, String>,
    #[serde(default)]
    pub steps: BTreeMap<String, String>,
    #[serde(default)]
    pub escalation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub agents: Vec<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub mcps: Vec<String>,
    /// MCPs del perfil cuyas tools se listan directamente en vez de pasar por
    /// Code Mode (`codemode: false` en la config del servidor).
    #[serde(default)]
    pub direct_mcps: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub plugins: Vec<String>,
    /// Package specs del catálogo de plugins; se cargan con el perfil sin
    /// instalarlos en la config global.
    #[serde(default)]
    pub plugin_packages: Vec<String>,
    /// Modelos que aparecen en el selector del chat, en el orden dado.
    #[serde(default)]
    pub models: Vec<String>,
    /// Modelo por defecto; se aplica a los agentes sin modelo asignado.
    #[serde(default)]
    pub model: Option<String>,
    /// Política de modelos por agente y fase; no entra en la huella.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_policy: Option<ModelPolicy>,
    /// Formato de descubrimiento de modelos por proveedor propio. Se inyecta
    /// en `providers.<id>.discovery` de la config del contexto.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub provider_discovery: BTreeMap<String, ProviderDiscoveryFormat>,
    #[serde(default)]
    pub tools: Option<Value>,
    #[serde(default)]
    pub permissions: Vec<Value>,
    /// Recorte por id de agente (skills y MCPs). No entra en la huella: se
    /// recarga en caliente y no obliga a levantar otro servidor.
    #[serde(default)]
    pub agent_filters: BTreeMap<String, AgentFilter>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

fn default_version() -> u32 {
    1
}

/// Formato de descubrimiento de modelos de un proveedor propio
/// (`providers.<id>.discovery` en opencode 2.6+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderDiscoveryFormat {
    Openai,
    Openrouter,
    Litellm,
}

impl ProviderDiscoveryFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Openrouter => "openrouter",
            Self::Litellm => "litellm",
        }
    }
}

/// Selección congelada de un template para un workspace concreto.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileLock {
    #[serde(default, alias = "templateId")]
    pub profile_id: Option<String>,
    #[serde(default, alias = "templateVersion")]
    pub profile_version: Option<u32>,
    /// Revisión del perfil del repo congelada en este worktree. `profile_version`
    /// se conserva por compatibilidad; el código nuevo usa esta.
    #[serde(default)]
    pub repo_profile_revision: Option<u32>,
    /// Capa AGENTS.md global del perfil (después del AGENTS.md global real).
    #[serde(default)]
    pub global_agents_md: Option<String>,
    /// Capa AGENTS.md del perfil del repo (no la del worktree).
    #[serde(default)]
    pub repo_agents_md: Option<String>,
    /// Subperfil del target: solo añade su capa AGENTS.md.
    #[serde(default)]
    pub subprofile_id: Option<String>,
    #[serde(default)]
    pub subprofile_version: Option<u32>,
    #[serde(default)]
    pub subprofile_agents_md: Option<String>,
    /// Overrides AGENTS.md de la feature: se aplican después de la capa
    /// correspondiente del perfil, sin tocar el perfil ni los AGENTS.md reales.
    #[serde(default)]
    pub feature_global_agents_md: Option<String>,
    #[serde(default)]
    pub feature_repo_agents_md: Option<String>,
    #[serde(default)]
    pub feature_subprofile_agents_md: Option<String>,
    #[serde(default)]
    pub frozen_at: u64,
    #[serde(default)]
    pub agents: Vec<AssetRef>,
    #[serde(default)]
    pub commands: Vec<AssetRef>,
    #[serde(default)]
    pub plugins: Vec<AssetRef>,
    #[serde(default)]
    pub plugin_packages: Vec<String>,
    #[serde(default)]
    pub skills: Vec<SkillRef>,
    #[serde(default)]
    pub mcps: BTreeMap<String, Value>,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub model: Option<String>,
    /// Descubrimiento de modelos por proveedor propio congelado con el perfil.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub provider_discovery: BTreeMap<String, ProviderDiscoveryFormat>,
    #[serde(default)]
    pub tools: Option<Value>,
    #[serde(default)]
    pub permissions: Vec<Value>,
    /// Recorte por id de agente congelado con el perfil.
    #[serde(default)]
    pub agent_filters: BTreeMap<String, AgentFilter>,
    /// Contenido del AGENTS.md del template en el momento de congelar.
    #[serde(default)]
    pub agents_md: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default)]
    pub version: u32,
    /// Raíz configurable de worktrees; `None` = `<appdata>/worktrees`.
    #[serde(default)]
    pub worktrees_root: Option<String>,
    #[serde(default, alias = "defaultTemplateId")]
    pub default_profile_id: Option<String>,
    /// Suspende los contextos sin actividad para liberar su proceso.
    #[serde(default = "default_suspend_inactive")]
    pub suspend_inactive_contexts: bool,
    /// Minutos sin actividad antes de suspender un contexto.
    #[serde(default = "default_context_idle_minutes")]
    pub context_idle_minutes: u32,
    /// Tema visual elegido (`dark`, `light`, `pitch`); `None` usa el oscuro.
    #[serde(default)]
    pub theme: Option<String>,
    /// Acento visual elegido (`verde`, `azul`, `violeta`).
    #[serde(default)]
    pub accent: Option<String>,
    /// Tipografía persistida como JSON (`uiFont`, `uiScale`, etc.).
    #[serde(default)]
    pub typography: Option<String>,
    /// Overrides de atajos persistidos como JSON.
    #[serde(default)]
    pub shortcuts: Option<String>,
    /// Activa avisos nativos del escritorio al terminar tareas o fallar.
    #[serde(default)]
    pub notifications: bool,
    /// Estilo de respuesta (`none`, `concise`, `finalOnly`, `detailed`, ...).
    #[serde(default)]
    pub response_style: Option<String>,
    /// Instrucciones libres para el estilo `custom`.
    #[serde(default)]
    pub response_style_custom: Option<String>,
    /// Variante de razonamiento (`none`, `low`, `medium`, `high`, `xhigh`).
    #[serde(default)]
    pub reasoning_variant: Option<String>,
}

fn default_suspend_inactive() -> bool {
    true
}

fn default_context_idle_minutes() -> u32 {
    30
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: 2,
            worktrees_root: None,
            default_profile_id: None,
            suspend_inactive_contexts: default_suspend_inactive(),
            context_idle_minutes: default_context_idle_minutes(),
            theme: None,
            accent: None,
            typography: None,
            shortcuts: None,
            notifications: false,
            response_style: None,
            response_style_custom: None,
            reasoning_variant: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpInfo {
    pub name: String,
    pub config: Value,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: String,
    pub source: String,
}

/// Agente, comando o plugin de la biblioteca global.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub agents: Vec<AssetInfo>,
    pub commands: Vec<AssetInfo>,
    pub plugins: Vec<AssetInfo>,
    pub skills: Vec<SkillInfo>,
    pub mcps: Vec<McpInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContextRuntimeState {
    Active,
    Starting,
    Suspended,
}

/// Estado runtime de una huella, incluya o no un proceso vivo.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextRuntimeInfo {
    pub context_hash: String,
    pub state: ContextRuntimeState,
    pub workspaces: Vec<String>,
    pub features: Vec<String>,
    pub base_url: Option<String>,
    pub last_activity_at: u64,
    pub suspended_at: Option<u64>,
    pub last_resume_ms: Option<u64>,
    pub last_freed_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub workspace_id: String,
    /// Huella del contexto que sirve este proceso.
    #[serde(default)]
    pub context_hash: String,
    pub base_url: String,
    pub password: String,
    pub port: u16,
    pub pid: u32,
    /// Modelo por defecto del contexto; la sesión lo recibe al crearse.
    #[serde(default)]
    pub model: Option<String>,
    /// Modelos que ofrece el perfil de este contexto.
    #[serde(default)]
    pub models: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub workspaces: Vec<Workspace>,
    pub repos: Vec<Repo>,
    pub profiles: Vec<ProfileManifest>,
    pub subprofiles: Vec<Subprofile>,
    pub settings: AppSettings,
    pub worktrees_root: String,
    pub running: Vec<ServerInfo>,
    pub data_dir: String,
    pub opencode_bin: Option<String>,
    pub error: Option<String>,
    pub notices: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigOutcome {
    pub workspace: Workspace,
    pub config_path: String,
    pub agents_path: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorkspaceInput {
    pub name: String,
    #[serde(default)]
    pub repo_id: Option<String>,
    #[serde(default)]
    pub project_path: Option<String>,
    #[serde(default, alias = "templateId")]
    pub profile_id: Option<String>,
    /// `principal`, `worktree` o `adhoc`.
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub base: Option<String>,
    #[serde(default)]
    pub worktree_path: Option<String>,
    #[serde(default)]
    pub use_existing_branch: bool,
    #[serde(default)]
    pub fetch: bool,
    #[serde(default)]
    pub issue: Option<IssueRef>,
    #[serde(default)]
    pub mcp_names: Vec<String>,
    #[serde(default)]
    pub skills: Vec<SkillRef>,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeStatus {
    pub exists: bool,
    pub dirty: bool,
    pub branch: Option<String>,
    pub path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCost {
    #[serde(default)]
    pub input: Option<f64>,
    #[serde(default)]
    pub output: Option<f64>,
    #[serde(default)]
    pub cache_read: Option<f64>,
    #[serde(default)]
    pub cache_write: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelLimit {
    #[serde(default)]
    pub context: Option<u64>,
    #[serde(default)]
    pub input: Option<u64>,
    #[serde(default)]
    pub output: Option<u64>,
}

/// Ficha de un modelo accesible: lo que expone el CLI de opencode cruzado con
/// el catálogo de models.dev que opencode mantiene en caché.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDetail {
    pub key: String,
    pub provider_id: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub reasoning: Option<bool>,
    #[serde(default)]
    pub tools: Option<bool>,
    #[serde(default)]
    pub attachment: Option<bool>,
    #[serde(default)]
    pub temperature: Option<bool>,
    #[serde(default)]
    pub input_modalities: Vec<String>,
    #[serde(default)]
    pub output_modalities: Vec<String>,
    #[serde(default)]
    pub cost: Option<ModelCost>,
    #[serde(default)]
    pub limit: Option<ModelLimit>,
    #[serde(default)]
    pub knowledge: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub last_updated: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub open_weights: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceStore {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoStore {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub repos: Vec<Repo>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStore {
    #[serde(default)]
    pub version: u32,
    #[serde(default, alias = "templates")]
    pub profiles: Vec<ProfileManifest>,
}

/// Subperfil de un target: no toca el catálogo del repo, solo añade una capa de
/// instrucciones al AGENTS.md combinado de ese worktree.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subprofile {
    pub id: String,
    #[serde(default)]
    pub repo_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubprofileStore {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub subprofiles: Vec<Subprofile>,
}

// ---------------------------------------------------------------------------
// Features
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureScope {
    pub id: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureRoot {
    #[serde(default)]
    pub repo_id: Option<String>,
    pub name: String,
    pub repo_path: String,
    pub base_branch: String,
    pub branch: String,
    pub relative_path: String,
    #[serde(default)]
    pub bootstrap: Vec<BootstrapEntry>,
    /// Capa AGENTS.md de la feature para el repo principal; `""` hereda la base
    /// del perfil del repo.
    #[serde(default)]
    pub instructions: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureTarget {
    pub id: String,
    #[serde(default)]
    pub repo_id: Option<String>,
    /// Subperfil que solo añade instrucciones AGENTS.md a este target.
    #[serde(default)]
    pub subprofile_id: Option<String>,
    pub name: String,
    pub repo_path: String,
    pub base_branch: String,
    pub branch: String,
    pub relative_path: String,
    #[serde(default)]
    pub scopes: Vec<FeatureScope>,
    #[serde(default)]
    pub bootstrap: Vec<BootstrapEntry>,
    /// Capa AGENTS.md de la feature para este repo/subrepo; `""` hereda la base
    /// del subperfil (o del perfil del repo si no hay subperfil).
    #[serde(default)]
    pub instructions: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureStep {
    pub id: String,
    #[serde(rename = "type")]
    pub step_type: String,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default)]
    pub scope_id: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    pub status: String,
    #[serde(default)]
    pub session_id: Option<String>,
    /// Huella del contexto donde vive `session_id`; `None` hasta lanzar el paso.
    #[serde(default)]
    pub context_hash: Option<String>,
}

/// Feature persistida. El dominio y la expansión de flujos viven en el frontend;
/// Rust solo guarda y materializa worktrees.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feature {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub flow: String,
    pub status: String,
    #[serde(default)]
    pub brief: String,
    /// Capa de instrucciones común a todos los worktrees de la feature. Se
    /// escribe en sus AGENTS.md combinados, no en el prompt de cada paso.
    #[serde(default)]
    pub instructions: String,
    /// Capa AGENTS.md global de la feature, después de la del perfil y del
    /// AGENTS.md global real.
    #[serde(default)]
    pub global_instructions: String,
    #[serde(default)]
    pub issue: Option<IssueRef>,
    pub directory: String,
    #[serde(default)]
    pub root: Option<FeatureRoot>,
    #[serde(default)]
    pub targets: Vec<FeatureTarget>,
    #[serde(default)]
    pub steps: Vec<FeatureStep>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureStore {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub features: Vec<Feature>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureArtifact {
    pub name: String,
    pub content: String,
}

/// Servidor y contexto efímero de una feature (coordinador). No es un
/// workspace: vive en `state.servers` como dueño `Feature`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureRunnerInfo {
    pub feature_id: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    /// Carpeta de trabajo de la sesión: raíz para el coordinador, worktree para
    /// un paso.
    pub directory: String,
    pub context_hash: String,
    pub server: ServerInfo,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// Estado de revisión de un worktree de feature against the repo profile and
/// its target subprofile.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureProfileStatus {
    /// `None` para la raíz.
    #[serde(default)]
    pub target_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub current_revision: Option<u32>,
    #[serde(default)]
    pub frozen_revision: Option<u32>,
    #[serde(default)]
    pub subprofile_id: Option<String>,
    #[serde(default)]
    pub subprofile_current: Option<u32>,
    #[serde(default)]
    pub subprofile_frozen: Option<u32>,
    pub pending: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvisionedWorktree {
    /// `root` o `target`.
    pub role: String,
    pub repo_path: String,
    pub path: String,
    pub branch: String,
    pub base: String,
}

/// Plan de borrado de una feature: una entrada por worktree/rama, sin tocar
/// disco. La UI lo usa para confirmar con la lista exacta de lo que se pierde.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureDeletePreview {
    pub feature_id: String,
    pub name: String,
    pub directory: String,
    pub worktrees: Vec<FeatureDeleteEntry>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureDeleteEntry {
    /// `root` o `target`.
    pub role: String,
    pub name: String,
    pub repo_path: String,
    pub path: String,
    pub branch: String,
    pub base_branch: String,
    pub exists: bool,
    pub dirty: bool,
    pub branch_exists: bool,
    /// La rama existe en `origin` o tiene upstream configurado.
    pub branch_published: bool,
    /// Worktree ajeno que tiene checkouteada la rama, si lo hay.
    #[serde(default)]
    pub branch_in_use: Option<String>,
    /// Motivo por el que la rama se conserva (`rama base`, `publicada en
    /// origin`, `en uso en <ruta>`); `None` si se puede borrar.
    #[serde(default)]
    pub protect_reason: Option<String>,
}

/// Rama que se conserva al borrar una feature, con su motivo.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureDeleteSkip {
    pub repo_path: String,
    pub branch: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureDeleteOutcome {
    /// `true` solo si no hubo errores; entonces la feature ya no está en el
    /// store y su carpeta se intentó borrar.
    pub feature_deleted: bool,
    #[serde(default)]
    pub removed_worktrees: Vec<String>,
    #[serde(default)]
    pub removed_branches: Vec<String>,
    /// Ramas conservadas por ser base, publicadas o estar en uso.
    #[serde(default)]
    pub kept_branches: Vec<FeatureDeleteSkip>,
    /// Fallos por worktree, rama o carpeta. Si hay alguno, la feature se queda.
    #[serde(default)]
    pub errors: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureProvisionOutcome {
    pub feature: Feature,
    pub worktrees: Vec<ProvisionedWorktree>,
    pub warnings: Vec<String>,
    /// Fallos de bootstrap obligatorio; si hay alguno, `blocked` es `true`.
    #[serde(default)]
    pub errors: Vec<String>,
    /// Entradas de bootstrap aplicadas (para mostrar progreso).
    #[serde(default)]
    pub applied: Vec<String>,
    pub blocked: bool,
}

/// Líneas de un fichero no rastreado, calculadas por Rust al leerlo.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitUntrackedStat {
    pub path: String,
    pub additions: u64,
    pub binary: bool,
}

/// Salida cruda de `git status` y su contexto. El frontend parsea el
/// porcelain y el numstat en `domain/workspace/git.ts`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStatusOutput {
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub upstream: Option<String>,
    #[serde(default)]
    pub ahead_behind: Option<String>,
    #[serde(default)]
    pub remote: Option<String>,
    pub main_branch: String,
    pub porcelain: String,
    pub numstat: String,
    #[serde(default)]
    pub untracked_stats: Vec<GitUntrackedStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitResult {
    pub oid: String,
}

/// Resultado de aplicar los cambios de un worktree sobre otro checkout.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitMergeResult {
    pub status: String,
    pub files: u64,
    pub additions: u64,
    pub deletions: u64,
    #[serde(default)]
    pub conflicts: Vec<String>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitPushResult {
    pub branch: String,
    pub remote: String,
    #[serde(default)]
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitSummary {
    pub hash: String,
    pub subject: String,
    #[serde(default)]
    pub body: String,
}

/// Estado de GitHub CLI para tarjeta y acciones de pull request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GhStatus {
    pub installed: bool,
    pub authenticated: bool,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    pub docs_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestReview {
    #[serde(default)]
    pub author: String,
    pub state: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub submitted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestComment {
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestInfo {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub url: String,
    #[serde(default)]
    pub is_draft: bool,
    pub base_branch: String,
    pub head_branch: String,
    #[serde(default)]
    pub review_decision: Option<String>,
    #[serde(default)]
    pub reviews: Vec<PullRequestReview>,
    #[serde(default)]
    pub comments: Vec<PullRequestComment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestCheck {
    pub name: String,
    pub state: String,
    /// `passed`, `failed`, `pending` o `skipped`.
    pub bucket: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub workflow: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePullRequestInput {
    pub project_path: String,
    pub base: String,
    pub head: String,
    pub title: String,
    pub body: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn workspace_antiguo_usa_defaults_y_aliases_de_template() {
        let workspace: Workspace = serde_json::from_value(json!({
            "id": "w1",
            "name": "demo",
            "projectPath": "/tmp/demo",
            "templateId": "perfil-1",
            "templateVersion": 3,
            "createdAt": 10,
            "updatedAt": 20
        }))
        .unwrap();
        assert_eq!(workspace.mode, WorkspaceMode::Adhoc);
        assert_eq!(workspace.profile_id.as_deref(), Some("perfil-1"));
        assert_eq!(workspace.profile_version, Some(3));
        assert_eq!(workspace.repo_id, None);
        assert!(workspace.issue.is_none());
        assert!(workspace.mcp_names.is_empty());
        assert!(workspace.skills.is_empty());
        assert!(!workspace.experimental_todo);
        assert!(!workspace.missing);
    }

    #[test]
    fn workspace_no_serializa_estado_solo_en_memoria() {
        let workspace = Workspace {
            id: "w1".into(),
            name: "demo".into(),
            project_path: "/tmp/demo".into(),
            missing: true,
            profile_pending: true,
            ..Workspace::default()
        };
        let value = serde_json::to_value(&workspace).unwrap();
        assert!(value.get("missing").is_none());
        assert!(value.get("profilePending").is_none());
    }

    #[test]
    fn workspace_mode_se_serializa_en_minusculas() {
        assert_eq!(
            serde_json::to_value(WorkspaceMode::Adhoc).unwrap(),
            json!("adhoc")
        );
        assert_eq!(
            serde_json::to_value(WorkspaceMode::Principal).unwrap(),
            json!("principal")
        );
        assert_eq!(
            serde_json::to_value(WorkspaceMode::Worktree).unwrap(),
            json!("worktree")
        );
        let mode: WorkspaceMode = serde_json::from_value(json!("worktree")).unwrap();
        assert_eq!(mode, WorkspaceMode::Worktree);
    }

    #[test]
    fn issue_ref_antiguo_sin_campos_nuevos_deserializa() {
        let issue: IssueRef = serde_json::from_value(json!({ "number": 7 })).unwrap();
        assert_eq!(issue.number, 7);
        assert_eq!(issue.title, "");
        assert!(issue.url.is_none());
        assert!(issue.body.is_none());
    }

    #[test]
    fn repo_sin_main_branch_usa_main() {
        let repo: Repo = serde_json::from_value(json!({
            "id": "r1",
            "name": "repo",
            "path": "/tmp/repo",
            "createdAt": 1,
            "updatedAt": 2
        }))
        .unwrap();
        assert_eq!(repo.main_branch, "main");
        assert_eq!(repo.provider, "");
        assert!(repo.profile_id.is_none());
        assert!(repo.bootstrap.is_empty());
    }

    #[test]
    fn app_settings_por_defecto_suspende_a_los_30_minutos() {
        let settings = AppSettings::default();
        assert_eq!(settings.version, 2);
        assert!(settings.suspend_inactive_contexts);
        assert_eq!(settings.context_idle_minutes, 30);

        let minimal: AppSettings = serde_json::from_value(json!({})).unwrap();
        assert!(minimal.suspend_inactive_contexts);
        assert_eq!(minimal.context_idle_minutes, 30);
        assert_eq!(minimal.version, 0);

        let legacy: AppSettings =
            serde_json::from_value(json!({ "defaultTemplateId": "p1" })).unwrap();
        assert_eq!(legacy.default_profile_id.as_deref(), Some("p1"));
        assert!(legacy.theme.is_none());
        assert!(legacy.accent.is_none());
        assert!(legacy.typography.is_none());
        assert!(legacy.shortcuts.is_none());
    }

    #[test]
    fn profile_manifest_por_defecto_version_uno_y_discovery_vacio() {
        let manifest: ProfileManifest = serde_json::from_value(json!({
            "id": "p1",
            "name": "Perfil"
        }))
        .unwrap();
        assert_eq!(manifest.version, 1);
        assert!(manifest.provider_discovery.is_empty());
        assert!(manifest.agent_filters.is_empty());

        let serialized = serde_json::to_value(&manifest).unwrap();
        assert!(serialized.get("providerDiscovery").is_none());
    }

    #[test]
    fn model_policy_roundtrip() {
        let policy = ModelPolicy {
            agents: BTreeMap::from([("review".into(), "modelo-a".into())]),
            steps: BTreeMap::from([("plan".into(), "modelo-b".into())]),
            escalation: Some("modelo-c".into()),
        };
        let value = serde_json::to_value(&policy).unwrap();
        let restored: ModelPolicy = serde_json::from_value(value).unwrap();
        assert_eq!(restored, policy);
    }
}
