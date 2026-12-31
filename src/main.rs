use opentemplates_ui::AppWindow;
use opentemplates_ui::app::bridge::{UiBridge, selected_workspace_id, show_error_banner};
use opentemplates_ui::app::runtime::AppRuntime;
#[cfg(test)]
use opentemplates_ui::app::view::{resolve_selection, workspace_items};
#[cfg(test)]
use opentemplates_ui::core::model::{Bootstrap, Workspace, WorkspaceMode};
use slint::{ComponentHandle, Model as _};

fn main() -> Result<(), slint::PlatformError> {
    let (runtime, startup_error) = match AppRuntime::start() {
        Ok(runtime) => (Some(runtime), None),
        Err(error) => {
            eprintln!("[opentemplates] no se pudo arrancar: {error}");
            (
                None,
                Some(format!("No se pudo arrancar la aplicación: {error}")),
            )
        }
    };

    let app = AppWindow::new()?;
    let bridge = runtime.as_ref().map(|runtime| UiBridge::new(runtime, &app));
    if let Some(error) = startup_error {
        show_error_banner(&app, error);
    }

    let select_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_select_workspace(move |index| {
        if let Some(app) = weak.upgrade() {
            app.set_selected_index(index);
            app.set_workspace_log("".into());
            if let Some(bridge) = &select_bridge
                && let Some(id) = selected_workspace_id(&app)
            {
                bridge.load_log(id);
            }
        }
    });

    let start_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_start_workspace(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &start_bridge {
            bridge.start_workspace(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo arrancar el workspace: la aplicación no está disponible",
            );
        }
    });

    let stop_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_stop_workspace(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &stop_bridge {
            bridge.stop_workspace(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo parar el workspace: la aplicación no está disponible",
            );
        }
    });

    let log_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_refresh_workspace_log(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &log_bridge {
            bridge.load_log(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo leer el log: la aplicación no está disponible",
            );
        }
    });

    let create_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_create_workspace(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let name = app.get_new_name().trim().to_string();
        let folder = app.get_new_folder().trim().to_string();
        let mode = app.get_new_mode().trim().to_string();
        let Some(bridge) = &create_bridge else {
            show_error_banner(
                &app,
                "No se pudo crear el workspace: la aplicación no está disponible",
            );
            return;
        };
        if mode == "adhoc" {
            bridge.create_workspace(name, folder);
        } else {
            let repo_id = selected_repo_id(&app).unwrap_or_default();
            bridge.create_repo_workspace(name, repo_id, mode);
        }
    });

    let weak = app.as_weak();
    app.on_select_repo(move |index| {
        if let Some(app) = weak.upgrade() {
            app.set_selected_repo_index(index);
        }
    });

    let repo_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_add_repo(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let path = app.get_repo_path().to_string();
        if let Some(bridge) = &repo_bridge {
            bridge.add_repo(path);
        } else {
            show_error_banner(
                &app,
                "No se pudo añadir el repositorio: la aplicación no está disponible",
            );
        }
    });

    let remove_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_remove_repo(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_repo_id(&app) else {
            show_error_banner(&app, "Selecciona un repositorio");
            return;
        };
        if let Some(bridge) = &remove_bridge {
            bridge.remove_repo(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo quitar el repositorio: la aplicación no está disponible",
            );
        }
    });

    let profile_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_set_repo_profile(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_repo_id(&app) else {
            show_error_banner(&app, "Selecciona un repositorio");
            return;
        };
        let profile = app.get_repo_profile().trim().to_string();
        if let Some(bridge) = &profile_bridge {
            bridge.update_repo_profile(id, Some(profile));
        } else {
            show_error_banner(
                &app,
                "No se pudo actualizar el perfil: la aplicación no está disponible",
            );
        }
    });

    let clear_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_clear_repo_profile(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_repo_id(&app) else {
            show_error_banner(&app, "Selecciona un repositorio");
            return;
        };
        if let Some(bridge) = &clear_bridge {
            bridge.update_repo_profile(id, None);
        } else {
            show_error_banner(
                &app,
                "No se pudo actualizar el perfil: la aplicación no está disponible",
            );
        }
    });

    let dismiss_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_dismiss_notice(move || {
        if let Some(bridge) = &dismiss_bridge {
            bridge.dismiss_notice();
        } else if let Some(app) = weak.upgrade() {
            app.set_notice_visible(false);
            app.set_notice_text("".into());
            app.set_notice_is_error(false);
        }
    });

    if let Some(bridge) = bridge.clone() {
        app.on_refresh(move || {
            bridge.refresh();
        });
    }

    let open_settings_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_open_settings(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        app.set_settings_visible(true);
        if let Some(bridge) = &open_settings_bridge {
            bridge.load_settings();
        } else {
            show_error_banner(
                &app,
                "No se pudieron cargar los ajustes: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_close_settings(move || {
        if let Some(app) = weak.upgrade() {
            app.set_settings_visible(false);
        }
    });

    let save_settings_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_save_settings(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let worktrees_root = app.get_settings_worktrees_root().to_string();
        let idle_minutes = app.get_settings_idle_minutes().to_string();
        if let Some(bridge) = &save_settings_bridge {
            bridge.save_settings(worktrees_root, idle_minutes);
        } else {
            show_error_banner(
                &app,
                "No se pudieron guardar los ajustes: la aplicación no está disponible",
            );
        }
    });

    let result = app.run();
    drop(runtime);
    result
}

fn selected_repo_id(app: &AppWindow) -> Option<String> {
    let index = app.get_selected_repo_index();
    if index < 0 {
        return None;
    }
    let repos = app.get_repos();
    repos
        .row_data(index as usize)
        .map(|repo| repo.id.to_string())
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
