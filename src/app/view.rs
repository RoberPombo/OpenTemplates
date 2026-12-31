//! Mapeo del bootstrap y del estado del núcleo a los modelos que consume Slint.

use std::collections::HashSet;

use crate::core::model::{
    Bootstrap, ContextRuntimeInfo, ContextRuntimeState, ProfileManifest, Repo, Workspace,
    WorkspaceMode,
};
use crate::{RepoItem, WorkspaceItem};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceState {
    Starting,
    Active,
    Suspended,
    Stopped,
}

impl WorkspaceState {
    pub fn from_runtime(state: ContextRuntimeState) -> Self {
        match state {
            ContextRuntimeState::Active => Self::Active,
            ContextRuntimeState::Starting => Self::Starting,
            ContextRuntimeState::Suspended => Self::Suspended,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Starting => "arrancando",
            Self::Active => "activo",
            Self::Suspended => "suspendido",
            Self::Stopped => "parado",
        }
    }

    pub fn is_active(self) -> bool {
        self == Self::Active
    }
}

fn mode_label(mode: WorkspaceMode) -> &'static str {
    match mode {
        WorkspaceMode::Adhoc => "ad-hoc",
        WorkspaceMode::Principal => "checkout principal",
        WorkspaceMode::Worktree => "worktree",
    }
}

/// Estado de un workspace combinando el estado runtime de su contexto y los
/// servidores activos. Si un contexto está arrancando o suspendido manda sobre
/// la ausencia de proceso vivo.
pub fn workspace_state(
    workspace_id: &str,
    active: &HashSet<&str>,
    runtime: &[ContextRuntimeInfo],
) -> WorkspaceState {
    let mut state = None;
    for info in runtime
        .iter()
        .filter(|info| info.workspaces.iter().any(|id| id == workspace_id))
    {
        let candidate = WorkspaceState::from_runtime(info.state);
        state = Some(match (state, candidate) {
            (_, WorkspaceState::Starting) | (Some(WorkspaceState::Starting), _) => {
                WorkspaceState::Starting
            }
            (_, WorkspaceState::Active) | (Some(WorkspaceState::Active), _) => {
                WorkspaceState::Active
            }
            (_, WorkspaceState::Suspended) | (Some(WorkspaceState::Suspended), _) => {
                WorkspaceState::Suspended
            }
            _ => WorkspaceState::Stopped,
        });
    }
    if let Some(state) = state {
        state
    } else if active.contains(workspace_id) {
        WorkspaceState::Active
    } else {
        WorkspaceState::Stopped
    }
}

pub fn workspace_item_with_state(workspace: &Workspace, state: WorkspaceState) -> WorkspaceItem {
    let mut segments = vec![mode_label(workspace.mode).to_string()];
    if let Some(branch) = workspace
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|branch| !branch.is_empty())
    {
        segments.push(branch.to_string());
    }
    let detail_state = if workspace.missing {
        "carpeta no encontrada"
    } else if workspace.profile_pending {
        "perfil pendiente"
    } else {
        state.label()
    };
    segments.push(detail_state.to_string());
    WorkspaceItem {
        id: workspace.id.as_str().into(),
        name: workspace.name.as_str().into(),
        detail: segments.join(" · ").into(),
        active: state.is_active(),
        state: state.label().into(),
        project_path: workspace.project_path.as_str().into(),
        mode: mode_label(workspace.mode).into(),
        branch: workspace.branch.clone().unwrap_or_default().into(),
    }
}

pub fn workspace_item(workspace: &Workspace, running: &HashSet<&str>) -> WorkspaceItem {
    let state = if running.contains(workspace.id.as_str()) {
        WorkspaceState::Active
    } else {
        WorkspaceState::Stopped
    };
    workspace_item_with_state(workspace, state)
}

pub fn workspace_items(bootstrap: &Bootstrap) -> Vec<WorkspaceItem> {
    let running: HashSet<&str> = bootstrap
        .running
        .iter()
        .map(|server| server.workspace_id.as_str())
        .collect();
    bootstrap
        .workspaces
        .iter()
        .map(|workspace| workspace_item(workspace, &running))
        .collect()
}

/// Igual que `workspace_items`, pero incorpora los estados runtime
/// (`arrancando`, `activo`, `suspendido`) para los contextos del núcleo.
pub fn workspace_items_with_runtime(
    bootstrap: &Bootstrap,
    runtime: &[ContextRuntimeInfo],
) -> Vec<WorkspaceItem> {
    let active: HashSet<&str> = bootstrap
        .running
        .iter()
        .map(|server| server.workspace_id.as_str())
        .collect();
    bootstrap
        .workspaces
        .iter()
        .map(|workspace| {
            let state = workspace_state(&workspace.id, &active, runtime);
            workspace_item_with_state(workspace, state)
        })
        .collect()
}

pub fn repo_item(repo: &Repo, profiles: &[ProfileManifest]) -> RepoItem {
    let profile = repo
        .profile_id
        .as_deref()
        .map(|id| {
            profiles
                .iter()
                .find(|profile| profile.id == id)
                .map(|profile| profile.name.as_str())
                .unwrap_or(id)
        })
        .unwrap_or("sin perfil");
    RepoItem {
        id: repo.id.as_str().into(),
        name: repo.name.as_str().into(),
        detail: format!("{} · perfil: {}", repo.path, profile).into(),
        profile: profile.into(),
    }
}

pub fn repo_items(bootstrap: &Bootstrap) -> Vec<RepoItem> {
    bootstrap
        .repos
        .iter()
        .map(|repo| repo_item(repo, &bootstrap.profiles))
        .collect()
}

/// Pestañas del layout principal del workspace. Las claves coinciden con la
/// propiedad `active-tab` de Slint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceTab {
    Workspace,
    Files,
    Chat,
    Changes,
    Preview,
}

impl WorkspaceTab {
    pub fn key(self) -> &'static str {
        match self {
            Self::Workspace => "workspace",
            Self::Files => "archivos",
            Self::Chat => "chat",
            Self::Changes => "cambios",
            Self::Preview => "preview",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "archivos" => Self::Files,
            "chat" => Self::Chat,
            "cambios" => Self::Changes,
            "preview" => Self::Preview,
            _ => Self::Workspace,
        }
    }

    /// Texto de estado vacío para las pestañas aún no conectadas; `None` para
    /// las que ya tienen contenido real.
    pub fn placeholder(self) -> Option<&'static str> {
        match self {
            Self::Workspace | Self::Files => None,
            Self::Chat => Some("La lista de sesiones y el chat llegarán en W3."),
            Self::Changes => Some("El estado de git y los diffs llegarán en W2."),
            Self::Preview => Some("La vista previa y su proxy llegarán en W8."),
        }
    }
}

/// Mantiene el índice seleccionado si sigue siendo válido; si no, elige el
/// primero disponible (o ninguno si la lista está vacía).
pub fn resolve_selection(current: i32, len: usize) -> i32 {
    if len == 0 {
        -1
    } else if current >= 0 && (current as usize) < len {
        current
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{AppSettings, ServerInfo};

    fn workspace(id: &str, name: &str) -> Workspace {
        Workspace {
            id: id.into(),
            name: name.into(),
            mode: WorkspaceMode::Adhoc,
            ..Workspace::default()
        }
    }

    fn runtime(hash: &str, state: ContextRuntimeState, workspace_ids: &[&str]) -> ContextRuntimeInfo {
        ContextRuntimeInfo {
            context_hash: hash.into(),
            state,
            workspaces: workspace_ids.iter().map(|id| id.to_string()).collect(),
            features: Vec::new(),
            base_url: None,
            last_activity_at: 0,
            suspended_at: None,
            last_resume_ms: None,
            last_freed_bytes: None,
        }
    }

    fn server(workspace_id: &str) -> ServerInfo {
        ServerInfo {
            workspace_id: workspace_id.into(),
            context_hash: String::new(),
            base_url: "http://127.0.0.1:4096".into(),
            password: String::new(),
            port: 4096,
            pid: 1,
            model: None,
            models: Vec::new(),
        }
    }

    #[test]
    fn mapea_los_cuatro_estados_desde_runtime_y_servidores() {
        let bootstrap = Bootstrap {
            workspaces: vec![
                workspace("w-start", "Arrancando"),
                workspace("w-active", "Activo"),
                workspace("w-susp", "Suspendido"),
                workspace("w-stop", "Parado"),
                workspace("w-server", "Servidor"),
            ],
            repos: Vec::new(),
            profiles: Vec::new(),
            subprofiles: Vec::new(),
            settings: AppSettings::default(),
            worktrees_root: String::new(),
            running: vec![server("w-server")],
            data_dir: String::new(),
            opencode_bin: None,
            error: None,
            notices: Vec::new(),
        };
        let runtime = vec![
            runtime("h1", ContextRuntimeState::Starting, &["w-start"]),
            runtime("h2", ContextRuntimeState::Active, &["w-active"]),
            runtime("h3", ContextRuntimeState::Suspended, &["w-susp"]),
        ];

        let items = workspace_items_with_runtime(&bootstrap, &runtime);

        assert_eq!(items[0].state, "arrancando");
        assert!(!items[0].active);
        assert_eq!(items[0].detail, "ad-hoc · arrancando");
        assert_eq!(items[1].state, "activo");
        assert!(items[1].active);
        assert_eq!(items[2].state, "suspendido");
        assert!(!items[2].active);
        assert_eq!(items[2].detail, "ad-hoc · suspendido");
        assert_eq!(items[3].state, "parado");
        assert_eq!(items[3].detail, "ad-hoc · parado");
        assert_eq!(items[4].state, "activo");
        assert!(items[4].active);
    }

    #[test]
    fn expone_ruta_modo_y_rama_del_workspace() {
        let mut ws = workspace("w1", "Demo");
        ws.project_path = "/tmp/demo".into();
        ws.mode = WorkspaceMode::Worktree;
        ws.branch = Some("feat/x".into());
        let item = workspace_item_with_state(&ws, WorkspaceState::Stopped);
        assert_eq!(item.project_path, "/tmp/demo");
        assert_eq!(item.mode, "worktree");
        assert_eq!(item.branch, "feat/x");
    }

    #[test]
    fn mapea_claves_de_pestana_y_deja_marcador_solo_en_las_pendientes() {
        let tabs = [
            (WorkspaceTab::Workspace, "workspace"),
            (WorkspaceTab::Files, "archivos"),
            (WorkspaceTab::Chat, "chat"),
            (WorkspaceTab::Changes, "cambios"),
            (WorkspaceTab::Preview, "preview"),
        ];
        for (tab, key) in tabs {
            assert_eq!(tab.key(), key);
            assert_eq!(WorkspaceTab::from_key(key), tab);
        }
        assert_eq!(
            WorkspaceTab::from_key("desconocida"),
            WorkspaceTab::Workspace
        );
        assert_eq!(WorkspaceTab::Workspace.placeholder(), None);
        assert_eq!(WorkspaceTab::Files.placeholder(), None);
        assert!(WorkspaceTab::Chat.placeholder().unwrap().contains("W3"));
        assert!(WorkspaceTab::Changes.placeholder().unwrap().contains("W2"));
        assert!(WorkspaceTab::Preview.placeholder().unwrap().contains("W8"));
    }
}
