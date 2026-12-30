slint::include_modules!();

use opentemplates_ui::app::runtime::AppRuntime;
use opentemplates_ui::core::model::{Bootstrap, Workspace, WorkspaceMode};
use slint::{Model, ModelRc, VecModel};
use std::collections::HashSet;
use std::rc::Rc;

fn mode_label(mode: WorkspaceMode) -> &'static str {
    match mode {
        WorkspaceMode::Adhoc => "ad-hoc",
        WorkspaceMode::Principal => "checkout principal",
        WorkspaceMode::Worktree => "worktree",
    }
}

fn workspace_item(workspace: &Workspace, running: &HashSet<&str>) -> WorkspaceItem {
    let active = running.contains(workspace.id.as_str());
    let mut segments = vec![mode_label(workspace.mode).to_string()];
    if let Some(branch) = workspace
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|branch| !branch.is_empty())
    {
        segments.push(branch.to_string());
    }
    let state = if workspace.missing {
        "carpeta no encontrada"
    } else if active {
        "activo"
    } else if workspace.profile_pending {
        "perfil pendiente"
    } else {
        "parado"
    };
    segments.push(state.to_string());
    WorkspaceItem {
        name: workspace.name.as_str().into(),
        detail: segments.join(" · ").into(),
        active,
    }
}

fn workspace_items(bootstrap: &Bootstrap) -> Vec<WorkspaceItem> {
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

/// Mantiene el índice seleccionado si sigue siendo válido; si no, elige el
/// primero disponible (o ninguno si la lista está vacía).
fn resolve_selection(current: i32, len: usize) -> i32 {
    if len == 0 {
        -1
    } else if current >= 0 && (current as usize) < len {
        current
    } else {
        0
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let runtime = match AppRuntime::start() {
        Ok(runtime) => Some(runtime),
        Err(error) => {
            eprintln!("[opentemplates] no se pudo arrancar: {error}");
            None
        }
    };
    let initial_items = match &runtime {
        Some(runtime) => {
            if let Some(error) = &runtime.bootstrap().error {
                eprintln!("[opentemplates] {error}");
            }
            workspace_items(runtime.bootstrap())
        }
        None => Vec::new(),
    };

    let app = AppWindow::new()?;

    let workspaces = Rc::new(VecModel::from(initial_items));
    app.set_workspaces(ModelRc::from(workspaces.clone()));
    let selected = resolve_selection(app.get_selected_index(), workspaces.row_count());
    app.set_selected_index(selected);

    let weak = app.as_weak();
    app.on_select_workspace(move |index| {
        if let Some(app) = weak.upgrade() {
            app.set_selected_index(index);
        }
    });

    let weak = app.as_weak();
    app.on_create_workspace(move || {
        if let Some(app) = weak.upgrade() {
            let name = app.get_new_name().trim().to_string();
            if name.is_empty() {
                return;
            }
            let index = workspaces.row_count() as i32;
            workspaces.push(WorkspaceItem {
                name: name.into(),
                detail: "nuevo".into(),
                active: false,
            });
            app.set_selected_index(index);
            app.set_new_name("".into());
        }
    });

    app.on_open_settings(|| {
        eprintln!("ajustes: pendiente de migrar");
    });

    let result = app.run();
    drop(runtime);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use opentemplates_ui::core::model::{AppSettings, ServerInfo};

    fn server(workspace_id: &str) -> ServerInfo {
        ServerInfo {
            workspace_id: workspace_id.to_string(),
            context_hash: String::new(),
            base_url: "http://127.0.0.1:4096".into(),
            password: String::new(),
            port: 4096,
            pid: 1,
            model: None,
            models: Vec::new(),
        }
    }

    fn bootstrap(workspaces: Vec<Workspace>, running: Vec<ServerInfo>) -> Bootstrap {
        Bootstrap {
            workspaces,
            repos: Vec::new(),
            profiles: Vec::new(),
            subprofiles: Vec::new(),
            settings: AppSettings::default(),
            worktrees_root: String::new(),
            running,
            data_dir: String::new(),
            opencode_bin: None,
            error: None,
            notices: Vec::new(),
        }
    }

    fn workspace(id: &str, name: &str, mode: WorkspaceMode) -> Workspace {
        Workspace {
            id: id.into(),
            name: name.into(),
            mode,
            ..Workspace::default()
        }
    }

    #[test]
    fn mapea_nombre_modo_rama_estado_y_activo() {
        let mut worktree = workspace("w2", "feature", WorkspaceMode::Worktree);
        worktree.branch = Some("feat/login".into());
        let mut principal = workspace("w3", "repo", WorkspaceMode::Principal);
        principal.branch = Some("main".into());
        principal.missing = true;
        let mut adhoc = workspace("w4", "docs", WorkspaceMode::Adhoc);
        adhoc.profile_pending = true;

        let boot = bootstrap(
            vec![
                workspace("w1", "suelto", WorkspaceMode::Adhoc),
                worktree,
                principal,
                adhoc,
            ],
            vec![server("w2")],
        );

        let items = workspace_items(&boot);

        assert_eq!(items.len(), 4);
        assert_eq!(items[0].name, "suelto");
        assert_eq!(items[0].detail, "ad-hoc · parado");
        assert!(!items[0].active);

        assert_eq!(items[1].name, "feature");
        assert_eq!(items[1].detail, "worktree · feat/login · activo");
        assert!(items[1].active);

        assert_eq!(items[2].name, "repo");
        assert_eq!(
            items[2].detail,
            "checkout principal · main · carpeta no encontrada"
        );
        assert!(!items[2].active);

        assert_eq!(items[3].name, "docs");
        assert_eq!(items[3].detail, "ad-hoc · perfil pendiente");
        assert!(!items[3].active);
    }

    #[test]
    fn omite_la_rama_si_esta_vacia() {
        let mut ws = workspace("w1", "vacio", WorkspaceMode::Adhoc);
        ws.branch = Some("  ".into());
        let items = workspace_items(&bootstrap(vec![ws], Vec::new()));
        assert_eq!(items[0].detail, "ad-hoc · parado");
    }

    #[test]
    fn conserva_la_seleccion_valida_y_corrige_la_invalida() {
        assert_eq!(resolve_selection(1, 3), 1);
        assert_eq!(resolve_selection(2, 3), 2);
        assert_eq!(resolve_selection(5, 3), 0);
        assert_eq!(resolve_selection(-1, 2), 0);
        assert_eq!(resolve_selection(0, 0), -1);
    }
}
