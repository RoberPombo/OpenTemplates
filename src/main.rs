#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use opentemplates_ui::AppWindow;
use opentemplates_ui::app::about as about_ui;
use opentemplates_ui::app::appearance::apply_appearance;
use opentemplates_ui::app::bridge::{
    UiBridge, apply_profile_form, apply_subprofile_form, selected_feature_id,
    selected_workspace_id, show_error_banner,
};
use opentemplates_ui::app::delegations::DelegationForm;
use opentemplates_ui::app::features::FeatureForm;
use opentemplates_ui::app::overlays::{self, OverlayContext, apply_overlay_spec};
use opentemplates_ui::app::palette::{self as palette_ui, PaletteState};
use opentemplates_ui::app::preview as preview_ui;
use opentemplates_ui::app::profiles::{ProfileForm, SubprofileForm};
use opentemplates_ui::app::race::RaceForm;
use opentemplates_ui::app::runtime::AppRuntime;
use opentemplates_ui::app::settings::{SettingsForm, preview_settings};
use opentemplates_ui::app::terminal as terminal_ui;
#[cfg(test)]
use opentemplates_ui::app::view::{resolve_selection, workspace_items};
use opentemplates_ui::core::domain::palette::{PaletteAction, ShortcutContext};
use opentemplates_ui::core::domain::theme::{CODE_FONTS, FontOption, UI_FONTS};
use opentemplates_ui::core::model::{AppSettings, Workspace, WorkspaceMode};
#[cfg(test)]
use opentemplates_ui::core::model::Bootstrap;
use opentemplates_ui::core::state::AppState;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use slint::{ComponentHandle, Model as _, ModelRc, VecModel};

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
    app.window().set_maximized(true);
    apply_font_options(&app);
    let bridge = runtime.as_ref().map(|runtime| UiBridge::new(runtime, &app));
    let app_state = runtime.as_ref().map(|runtime| Arc::clone(runtime.state()));
    let palette_state = Rc::new(RefCell::new(PaletteState::default()));
    let recent_ids = Rc::new(RefCell::new(Vec::<String>::new()));
    if let Some(error) = startup_error {
        show_error_banner(&app, error);
    }

    let about = about_ui::about_info();
    app.set_about_app_name(about.app_name.into());
    app.set_about_app_version(about.app_version.into());
    app.set_about_app_license(about.app_license.into());
    app.set_about_description(about.description.into());
    app.set_about_slint_version(about.slint_version.into());
    app.set_about_slint_attribution(about.slint_attribution.into());

    let select_bridge = bridge.clone();
    let select_recent = Rc::clone(&recent_ids);
    let weak = app.as_weak();
    app.on_select_workspace(move |index| {
        if let Some(app) = weak.upgrade() {
            app.set_selected_index(index);
            if let Some(id) = selected_workspace_id(&app) {
                remember_recent(&select_recent, &id);
            }
            app.set_workspace_log("".into());
            app.set_chat_selected_session("".into());
            app.set_chat_status("".into());
            app.set_chat_blocks(ModelRc::from(Rc::new(VecModel::from(
                Vec::<opentemplates_ui::ChatBlockItem>::new(),
            ))));
            app.set_chat_stream_blocks(ModelRc::from(Rc::new(VecModel::from(
                Vec::<opentemplates_ui::ChatBlockItem>::new(),
            ))));
            app.set_chat_busy(false);
            app.set_chat_goal_text("".into());
            app.set_chat_goal_max_turns("5".into());
            app.set_chat_goal_max_cost("".into());
            app.set_chat_goal_status("".into());
            app.set_chat_goal_editing(false);
            if let Some(bridge) = &select_bridge {
                bridge.stop_chat_stream();
            }
            if let Some(id) = selected_workspace_id(&app)
                && let Some(bridge) = &select_bridge {
                    bridge.load_log(id.clone());
                    let active = app
                        .get_workspaces()
                        .row_data(index.max(0) as usize)
                        .is_some_and(|item| item.active);
                    if app.get_active_tab() == "chat" && active {
                        bridge.load_chat(id.clone(), None);
                    }
                    if app.get_active_tab() == "delegaciones" {
                        bridge.refresh_delegations();
                    }
                    if app.get_dock_open() {
                        match app.get_dock_tab().as_str() {
                            "cambios" => {
                                bridge.load_changes(id.clone(), app.get_changes_diff_staged());
                            }
                            "terminal" => match terminal_size_from_window(&app) {
                                Ok((rows, cols)) => bridge.open_terminal(id.clone(), rows, cols),
                                Err(error) => show_error_banner(&app, error),
                            },
                            _ => {}
                        }
                    }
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

    let dismiss_toast_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_dismiss_toast(move |id| {
        if let Some(bridge) = &dismiss_toast_bridge {
            bridge.dismiss_toast(id);
        } else if let Some(app) = weak.upgrade() {
            app.set_toasts(ModelRc::from(Rc::new(VecModel::from(
                Vec::<opentemplates_ui::ToastItem>::new(),
            ))));
        }
    });

    let overlay_state = app_state.clone();
    let weak = app.as_weak();
    app.on_request_overlay(move |action| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let action = action.as_str();
        let context = match action {
            overlays::DELETE_WORKSPACE => {
                workspace_delete_context(overlay_state.as_ref(), &app)
            }
            overlays::DELETE_CONTEXTS => OverlayContext {
                count: app.get_context_candidates().row_count(),
                ..OverlayContext::default()
            },
            overlays::REMOVE_REPO => OverlayContext {
                name: selected_repo_name(&app),
                ..OverlayContext::default()
            },
            overlays::DELETE_PROFILE => OverlayContext {
                name: app.get_profile_name().to_string(),
                ..OverlayContext::default()
            },
            overlays::DELETE_SUBPROFILE => OverlayContext {
                name: app.get_subprofile_name().to_string(),
                ..OverlayContext::default()
            },
            overlays::OVERWRITE_SESSION_FILE => OverlayContext {
                path: app.get_session_file_path().to_string(),
                ..OverlayContext::default()
            },
            overlays::COMMIT_CHANGES => OverlayContext {
                warning: app.get_changes_commit_warning().to_string(),
                ..OverlayContext::default()
            },
            overlays::DELETE_FEATURE => OverlayContext {
                name: app.get_feature_name().to_string(),
                warning: app.get_feature_delete_warning().to_string(),
                ..OverlayContext::default()
            },
            overlays::RACE_ACTION => OverlayContext {
                custom_title: app.get_race_confirm_title().to_string(),
                custom_message: app.get_race_confirm_text().to_string(),
                danger: app.get_race_confirm_action() == "discard",
                ..OverlayContext::default()
            },
            _ => OverlayContext::default(),
        };
        let Some(spec) = overlays::overlay_for(action, &context) else {
            return;
        };
        apply_overlay_spec(&app, &spec);
    });

    let weak = app.as_weak();
    app.on_overlay_cancel(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let action = app.get_overlay_action().to_string();
        app.set_overlay_visible(false);
        app.set_overlay_action("".into());
        match action.as_str() {
            overlays::OVERWRITE_SESSION_FILE => app.invoke_cancel_overwrite_session_file(),
            overlays::COMMIT_CHANGES => app.invoke_cancel_commit_confirm(),
            overlays::DELETE_FEATURE => app.invoke_cancel_feature_delete(),
            overlays::RACE_ACTION => app.invoke_cancel_race_action(),
            overlays::DELETE_CONTEXTS => app.set_context_cleanup_confirm(false),
            _ => {}
        }
    });

    let confirm_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_overlay_confirm(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let action = app.get_overlay_action().to_string();
        app.set_overlay_visible(false);
        app.set_overlay_action("".into());
        match action.as_str() {
            overlays::DELETE_WORKSPACE | overlays::DELETE_WORKSPACE_FORCE => {
                let force = action == overlays::DELETE_WORKSPACE_FORCE;
                let Some(id) = selected_workspace_id(&app) else {
                    show_error_banner(&app, "Selecciona un workspace");
                    return;
                };
                if let Some(bridge) = &confirm_bridge {
                    bridge.delete_workspace(id, force);
                } else {
                    show_error_banner(
                        &app,
                        "No se pudo eliminar el workspace: la aplicación no está disponible",
                    );
                }
            }
            overlays::DELETE_CONTEXTS => {
                app.set_context_cleanup_confirm(false);
                app.invoke_delete_contexts();
            }
            overlays::OVERWRITE_SESSION_FILE => {
                app.set_session_file_overwrite_pending(false);
                app.invoke_confirm_overwrite_session_file();
            }
            overlays::COMMIT_CHANGES => {
                app.set_changes_commit_confirm(false);
                app.invoke_confirm_commit_changes();
            }
            overlays::DELETE_FEATURE => {
                app.set_feature_delete_preview_visible(false);
                app.invoke_confirm_feature_delete();
            }
            overlays::RACE_ACTION => {
                app.set_race_confirm_visible(false);
                app.invoke_confirm_race_action();
            }
            overlays::REMOVE_REPO => app.invoke_remove_repo(),
            overlays::DELETE_PROFILE => app.invoke_delete_profile(),
            overlays::DELETE_SUBPROFILE => app.invoke_delete_subprofile(),
            _ => {}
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

    let close_state = app_state.clone();
    let weak = app.as_weak();
    app.on_close_settings(move || {
        if let Some(app) = weak.upgrade() {
            if let Some(state) = &close_state {
                apply_appearance(&app, &current_settings(state));
            }
            app.set_settings_visible(false);
        }
    });

    let save_settings_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_save_settings(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let form = settings_form_from_window(&app);
        if let Some(bridge) = &save_settings_bridge {
            bridge.save_settings(form);
        } else {
            show_error_banner(
                &app,
                "No se pudieron guardar los ajustes: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_open_about(move || {
        if let Some(app) = weak.upgrade() {
            app.set_about_visible(true);
        }
    });

    let weak = app.as_weak();
    app.on_close_about(move || {
        if let Some(app) = weak.upgrade() {
            app.set_about_visible(false);
        }
    });

    let check_updates_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_check_updates(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        if let Some(bridge) = &check_updates_bridge {
            app.set_about_update_status("Buscando actualizaciones…".into());
            bridge.check_updates(true);
        } else {
            app.set_about_update_status(
                "No se pudo comprobar: la aplicación no está disponible".into(),
            );
        }
    });

    let install_update_bridge = bridge.clone();
    app.on_update_install(move || {
        if let Some(bridge) = &install_update_bridge {
            bridge.install_update();
        }
    });

    let dismiss_update_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_update_dismiss(move || {
        if let Some(bridge) = &dismiss_update_bridge {
            bridge.dismiss_update();
        } else if let Some(app) = weak.upgrade() {
            app.set_update_visible(false);
        }
    });

    let weak = app.as_weak();
    app.on_select_profile(move |index| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        app.set_selected_profile_index(index);
        if index >= 0
            && let Some(item) = app.get_profiles().row_data(index as usize)
        {
            apply_profile_form(
                &app,
                &ProfileForm {
                    id: item.id.to_string(),
                    name: item.name.to_string(),
                    description: item.description.to_string(),
                    model: item.model.to_string(),
                    models: item.models.to_string(),
                },
            );
        }
    });

    let weak = app.as_weak();
    app.on_new_profile(move || {
        if let Some(app) = weak.upgrade() {
            app.set_selected_profile_index(-1);
            apply_profile_form(&app, &ProfileForm::default());
        }
    });

    let save_profile_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_save_profile(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let form = profile_form_from_window(&app);
        if let Some(bridge) = &save_profile_bridge {
            bridge.save_profile(form);
        } else {
            show_error_banner(
                &app,
                "No se pudo guardar el perfil: la aplicación no está disponible",
            );
        }
    });

    let duplicate_profile_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_duplicate_profile(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(source_id) = selected_profile_id(&app) else {
            show_error_banner(&app, "Selecciona un perfil");
            return;
        };
        let form = profile_form_from_window(&app);
        if let Some(bridge) = &duplicate_profile_bridge {
            bridge.duplicate_profile(source_id, form);
        } else {
            show_error_banner(
                &app,
                "No se pudo duplicar el perfil: la aplicación no está disponible",
            );
        }
    });

    let delete_profile_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_delete_profile(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_profile_id(&app) else {
            show_error_banner(&app, "Selecciona un perfil");
            return;
        };
        if let Some(bridge) = &delete_profile_bridge {
            bridge.delete_profile(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo borrar el perfil: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_select_subprofile(move |index| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        app.set_selected_subprofile_index(index);
        if index >= 0
            && let Some(item) = app.get_subprofiles().row_data(index as usize)
        {
            apply_subprofile_form(
                &app,
                &SubprofileForm {
                    id: item.id.to_string(),
                    name: item.name.to_string(),
                    repo_id: item.repo.to_string(),
                    instructions: item.instructions.to_string(),
                },
            );
        }
    });

    let weak = app.as_weak();
    app.on_new_subprofile(move || {
        if let Some(app) = weak.upgrade() {
            app.set_selected_subprofile_index(-1);
            apply_subprofile_form(&app, &SubprofileForm::default());
        }
    });

    let save_subprofile_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_save_subprofile(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let form = subprofile_form_from_window(&app);
        if let Some(bridge) = &save_subprofile_bridge {
            bridge.save_subprofile(form);
        } else {
            show_error_banner(
                &app,
                "No se pudo guardar el subperfil: la aplicación no está disponible",
            );
        }
    });

    let delete_subprofile_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_delete_subprofile(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_subprofile_id(&app) else {
            show_error_banner(&app, "Selecciona un subperfil");
            return;
        };
        if let Some(bridge) = &delete_subprofile_bridge {
            bridge.delete_subprofile(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo borrar el subperfil: la aplicación no está disponible",
            );
        }
    });

    let load_agents_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_load_agents(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let scope = app.get_agents_scope().to_string();
        let target = app.get_agents_target().to_string();
        let fallback = agents_fallback(&app, &scope);
        if let Some(bridge) = &load_agents_bridge {
            bridge.load_agents(scope, target, fallback);
        } else {
            show_error_banner(
                &app,
                "No se pudo cargar AGENTS.md: la aplicación no está disponible",
            );
        }
    });

    let save_agents_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_save_agents(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let scope = app.get_agents_scope().to_string();
        let target = app.get_agents_target().to_string();
        let content = app.get_agents_content().to_string();
        let fallback = agents_fallback(&app, &scope);
        if let Some(bridge) = &save_agents_bridge {
            bridge.save_agents(scope, target, fallback, content);
        } else {
            show_error_banner(
                &app,
                "No se pudo guardar AGENTS.md: la aplicación no está disponible",
            );
        }
    });

    let open_contexts_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_open_contexts(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        app.set_settings_visible(true);
        app.set_settings_tab("contextos".into());
        if let Some(bridge) = &open_contexts_bridge {
            bridge.load_contexts();
        } else {
            show_error_banner(
                &app,
                "No se pudieron cargar los contextos: la aplicación no está disponible",
            );
        }
    });

    let import_session_file_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_import_session_file(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let path = app.get_session_file_path().trim().to_string();
        if let Some(bridge) = &import_session_file_bridge {
            bridge.prompt_import_session_file(path);
        } else {
            show_error_banner(
                &app,
                "No se pudo importar el fichero de sesión: la aplicación no está disponible",
            );
        }
    });

    let export_session_file_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_export_session_file(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let path = app.get_session_file_path().trim().to_string();
        let contents = app.get_session_file_contents().to_string();
        let format = app.get_session_file_format().to_string();
        if let Some(bridge) = &export_session_file_bridge {
            bridge.prompt_export_session_file(path, contents, format);
        } else {
            show_error_banner(
                &app,
                "No se pudo exportar el fichero de sesión: la aplicación no está disponible",
            );
        }
    });

    let overwrite_session_file_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_confirm_overwrite_session_file(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let path = app.get_session_file_path().trim().to_string();
        let contents = app.get_session_file_contents().to_string();
        let format = app.get_session_file_format().to_string();
        if let Some(bridge) = &overwrite_session_file_bridge {
            bridge.export_session_file(path, contents, format, true);
        } else {
            show_error_banner(
                &app,
                "No se pudo sobrescribir el fichero de sesión: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_cancel_overwrite_session_file(move || {
        if let Some(app) = weak.upgrade() {
            app.set_session_file_overwrite_pending(false);
            app.set_session_file_result("".into());
        }
    });

    let load_contexts_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_load_contexts(move || {
        if let Some(bridge) = &load_contexts_bridge {
            bridge.load_contexts();
        } else if let Some(app) = weak.upgrade() {
            show_error_banner(
                &app,
                "No se pudieron cargar los contextos: la aplicación no está disponible",
            );
        }
    });

    let delete_contexts_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_delete_contexts(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        app.set_context_cleanup_confirm(false);
        let model = app.get_context_candidates();
        let mut hashes = Vec::new();
        for index in 0..model.row_count() {
            if let Some(item) = model.row_data(index) {
                let hash = item.hash.to_string();
                if !hash.is_empty() {
                    hashes.push(hash);
                }
            }
        }
        if hashes.is_empty() {
            show_error_banner(&app, "No hay contextos candidatos para borrar");
            return;
        }
        if let Some(bridge) = &delete_contexts_bridge {
            bridge.delete_contexts(hashes);
        } else {
            show_error_banner(
                &app,
                "No se pudieron borrar los contextos: la aplicación no está disponible",
            );
        }
    });

    let open_changes_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_open_changes(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            return;
        };
        if let Some(bridge) = &open_changes_bridge {
            bridge.load_changes(id, false);
        } else {
            show_error_banner(
                &app,
                "No se pudo cargar el estado de git: la aplicación no está disponible",
            );
        }
    });

    let refresh_changes_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_refresh_changes(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &refresh_changes_bridge {
            bridge.refresh_changes(id, app.get_changes_diff_staged());
        } else {
            show_error_banner(
                &app,
                "No se pudo cargar el estado de git: la aplicación no está disponible",
            );
        }
    });

    let stage_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_stage_file(move |path| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &stage_bridge {
            bridge.stage_changes(
                id,
                vec![path.to_string()],
                app.get_changes_diff_staged(),
            );
        } else {
            show_error_banner(
                &app,
                "No se pudo preparar el archivo: la aplicación no está disponible",
            );
        }
    });

    let unstage_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_unstage_file(move |path| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &unstage_bridge {
            bridge.unstage_changes(
                id,
                vec![path.to_string()],
                app.get_changes_diff_staged(),
            );
        } else {
            show_error_banner(
                &app,
                "No se pudo quitar el archivo del índice: la aplicación no está disponible",
            );
        }
    });

    let diff_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_show_diff(move |staged| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &diff_bridge {
            bridge.load_diff(id, staged);
        } else {
            show_error_banner(
                &app,
                "No se pudo cargar el diff: la aplicación no está disponible",
            );
        }
    });

    let commit_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_commit_changes(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let message = app.get_changes_commit_message().to_string();
        if let Some(bridge) = &commit_bridge {
            bridge.commit_changes(id, message, false, app.get_changes_diff_staged());
        } else {
            show_error_banner(
                &app,
                "No se pudo crear el commit: la aplicación no está disponible",
            );
        }
    });

    let confirm_commit_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_confirm_commit_changes(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let message = app.get_changes_commit_message().to_string();
        if let Some(bridge) = &confirm_commit_bridge {
            bridge.commit_changes(id, message, true, app.get_changes_diff_staged());
        } else {
            show_error_banner(
                &app,
                "No se pudo crear el commit: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_cancel_commit_confirm(move || {
        if let Some(app) = weak.upgrade() {
            app.set_changes_commit_confirm(false);
            app.set_changes_commit_warning("".into());
        }
    });

    let push_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_push_changes(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &push_bridge {
            bridge.push_changes(id, app.get_changes_diff_staged());
        } else {
            show_error_banner(
                &app,
                "No se pudo publicar la rama: la aplicación no está disponible",
            );
        }
    });

    let merge_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_merge_worktree(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let source = app.get_changes_merge_source().trim().to_string();
        let base = app.get_changes_merge_base().trim().to_string();
        if let Some(bridge) = &merge_bridge {
            bridge.merge_worktree(id, source, base, app.get_changes_diff_staged());
        } else {
            show_error_banner(
                &app,
                "No se pudo fusionar el worktree: la aplicación no está disponible",
            );
        }
    });

    let gh_status_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_load_gh_status(move || {
        if let Some(bridge) = &gh_status_bridge {
            bridge.load_gh_status();
        } else if let Some(app) = weak.upgrade() {
            show_error_banner(
                &app,
                "No se pudo comprobar gh: la aplicación no está disponible",
            );
        }
    });

    let pr_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_load_pr(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &pr_bridge {
            bridge.load_pr(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo consultar la pull request: la aplicación no está disponible",
            );
        }
    });

    let checks_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_load_pr_checks(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &checks_bridge {
            bridge.load_pr_checks(id);
        } else {
            show_error_banner(
                &app,
                "No se pudieron consultar los checks: la aplicación no está disponible",
            );
        }
    });

    let draft_pr_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_draft_pr(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &draft_pr_bridge {
            bridge.draft_pr(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo generar el borrador de PR: la aplicación no está disponible",
            );
        }
    });

    let create_pr_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_create_pr(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let base = app.get_gh_pr_base().trim().to_string();
        let head = app.get_gh_pr_head().trim().to_string();
        let title = app.get_gh_pr_title().trim().to_string();
        let body = app.get_gh_pr_body().to_string();
        if let Some(bridge) = &create_pr_bridge {
            bridge.create_pr(id, base, head, title, body);
        } else {
            show_error_banner(
                &app,
                "No se pudo crear la pull request: la aplicación no está disponible",
            );
        }
    });

    let open_chat_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_open_chat(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            return;
        };
        let selected = app.get_chat_selected_session().trim().to_string();
        if let Some(bridge) = &open_chat_bridge {
            bridge.load_chat(id, (!selected.is_empty()).then_some(selected));
        } else {
            show_error_banner(
                &app,
                "No se pudo cargar el chat: la aplicación no está disponible",
            );
        }
    });

    let refresh_chat_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_refresh_chat(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let selected = app.get_chat_selected_session().trim().to_string();
        if let Some(bridge) = &refresh_chat_bridge {
            bridge.load_chat(id, (!selected.is_empty()).then_some(selected));
        } else {
            show_error_banner(
                &app,
                "No se pudo cargar el chat: la aplicación no está disponible",
            );
        }
    });

    let select_chat_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_select_chat_session(move |session_id| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let session_id = session_id.trim().to_string();
        if session_id.is_empty() {
            return;
        }
        if let Some(bridge) = &select_chat_bridge {
            bridge.load_chat(id, Some(session_id));
        } else {
            show_error_banner(
                &app,
                "No se pudo abrir la sesión: la aplicación no está disponible",
            );
        }
    });

    let new_chat_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_new_chat_session(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &new_chat_bridge {
            bridge.new_chat_session(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo crear la sesión: la aplicación no está disponible",
            );
        }
    });

    let send_chat_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_send_chat_message(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let session_id = app.get_chat_selected_session().trim().to_string();
        if session_id.is_empty() {
            show_error_banner(&app, "Selecciona o crea una sesión antes de enviar");
            return;
        }
        let text = app.get_chat_input().to_string();
        if text.trim().is_empty() {
            show_error_banner(&app, "El mensaje está vacío");
            return;
        }
        if let Some(bridge) = &send_chat_bridge {
            bridge.send_chat_message(id, session_id, text);
        } else {
            show_error_banner(
                &app,
                "No se pudo enviar el mensaje: la aplicación no está disponible",
            );
        }
    });

    let permission_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_chat_permission_decision(move |request_id, decision| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let session_id = app.get_chat_selected_session().trim().to_string();
        if session_id.is_empty() {
            show_error_banner(&app, "Selecciona o crea una sesión");
            return;
        }
        if let Some(bridge) = &permission_bridge {
            bridge.chat_permission_decision(
                id,
                session_id,
                request_id.to_string(),
                decision.to_string(),
            );
        } else {
            show_error_banner(
                &app,
                "No se pudo responder el permiso: la aplicación no está disponible",
            );
        }
    });

    let form_reply_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_chat_form_reply(move |form_id| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let session_id = app.get_chat_selected_session().trim().to_string();
        if session_id.is_empty() {
            show_error_banner(&app, "Selecciona o crea una sesión");
            return;
        }
        let answer = app.get_chat_form_answer().to_string();
        if let Some(bridge) = &form_reply_bridge {
            bridge.chat_form_reply(id, session_id, form_id.to_string(), answer);
        } else {
            show_error_banner(
                &app,
                "No se pudo responder el formulario: la aplicación no está disponible",
            );
        }
    });

    let form_cancel_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_chat_form_cancel(move |form_id| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let session_id = app.get_chat_selected_session().trim().to_string();
        if session_id.is_empty() {
            show_error_banner(&app, "Selecciona o crea una sesión");
            return;
        }
        if let Some(bridge) = &form_cancel_bridge {
            bridge.chat_form_cancel(id, session_id, form_id.to_string());
        } else {
            show_error_banner(
                &app,
                "No se pudo cancelar el formulario: la aplicación no está disponible",
            );
        }
    });

    let save_goal_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_save_chat_goal(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(workspace_id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let session_id = app.get_chat_selected_session().trim().to_string();
        if session_id.is_empty() {
            show_error_banner(&app, "Selecciona o crea una sesión antes de definir el objetivo");
            return;
        }
        let text = app.get_chat_goal_text().to_string();
        let max_turns = app.get_chat_goal_max_turns().to_string();
        let max_cost = app.get_chat_goal_max_cost().to_string();
        if let Some(bridge) = &save_goal_bridge {
            bridge.save_chat_goal(workspace_id, session_id, text, max_turns, max_cost);
        } else {
            show_error_banner(
                &app,
                "No se pudo guardar el objetivo: la aplicación no está disponible",
            );
        }
    });

    let remove_goal_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_remove_chat_goal(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(workspace_id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let session_id = app.get_chat_selected_session().trim().to_string();
        if session_id.is_empty() {
            show_error_banner(&app, "Selecciona o crea una sesión");
            return;
        }
        if let Some(bridge) = &remove_goal_bridge {
            bridge.remove_chat_goal(workspace_id, session_id);
        } else {
            show_error_banner(
                &app,
                "No se pudo quitar el objetivo: la aplicación no está disponible",
            );
        }
    });

    let refresh_features_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_refresh_features(move || {
        if let Some(bridge) = &refresh_features_bridge {
            bridge.refresh_features();
        } else if let Some(app) = weak.upgrade() {
            show_error_banner(
                &app,
                "No se pudieron cargar las features: la aplicación no está disponible",
            );
        }
    });

    let select_feature_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_select_feature(move |index| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        app.set_selected_feature_index(index);
        app.set_feature_artifact_name("".into());
        app.set_feature_artifact_content("".into());
        app.set_feature_result("".into());
        app.set_feature_result_is_error(false);
        app.set_feature_delete_preview_visible(false);
        app.set_feature_force_dirty(false);
        app.set_feature_delete_warning("".into());
        app.set_feature_delete_entries(ModelRc::from(Rc::new(VecModel::from(
            Vec::<opentemplates_ui::FeatureDeleteEntryItem>::new(),
        ))));
        if index < 0 {
            return;
        }
        let Some(item) = app.get_features().row_data(index as usize) else {
            return;
        };
        if let Some(bridge) = &select_feature_bridge {
            bridge.select_feature(item.id.to_string());
        } else {
            show_error_banner(
                &app,
                "No se pudo cargar la feature: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_new_feature(move || {
        if let Some(app) = weak.upgrade() {
            reset_feature_editor(&app);
        }
    });

    let save_feature_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_save_feature(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let form = feature_form_from_window(&app);
        if let Some(bridge) = &save_feature_bridge {
            bridge.save_feature(form);
        } else {
            show_error_banner(
                &app,
                "No se pudo guardar la feature: la aplicación no está disponible",
            );
        }
    });

    let save_instructions_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_save_feature_instructions(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_feature_id(&app) else {
            show_error_banner(&app, "Selecciona o guarda una feature");
            return;
        };
        let content = app.get_feature_instructions().to_string();
        if let Some(bridge) = &save_instructions_bridge {
            bridge.save_feature_instructions(id, content);
        } else {
            show_error_banner(
                &app,
                "No se pudieron guardar las instrucciones: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_select_feature_artifact(move |name| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let artifacts = app.get_feature_artifacts();
        for index in 0..artifacts.row_count() {
            let Some(item) = artifacts.row_data(index) else {
                continue;
            };
            if item.name.as_str() == name.as_str() {
                app.set_feature_artifact_name(item.name);
                app.set_feature_artifact_content(item.content);
                break;
            }
        }
    });

    let write_artifact_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_write_feature_artifact(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_feature_id(&app) else {
            show_error_banner(&app, "Selecciona o guarda una feature");
            return;
        };
        let name = app.get_feature_artifact_name().trim().to_string();
        let content = app.get_feature_artifact_content().to_string();
        if name.is_empty() {
            show_error_banner(&app, "Escribe el nombre del artefacto");
            return;
        }
        if let Some(bridge) = &write_artifact_bridge {
            bridge.write_feature_artifact(id, name, content);
        } else {
            show_error_banner(
                &app,
                "No se pudo guardar el artefacto: la aplicación no está disponible",
            );
        }
    });

    let confirm_feature_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_confirm_feature(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_feature_id(&app) else {
            show_error_banner(&app, "Selecciona o guarda una feature");
            return;
        };
        if let Some(bridge) = &confirm_feature_bridge {
            bridge.confirm_feature(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo preparar la feature: la aplicación no está disponible",
            );
        }
    });

    let advance_feature_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_advance_feature_step(move |step_id, action| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_feature_id(&app) else {
            show_error_banner(&app, "Selecciona o guarda una feature");
            return;
        };
        if let Some(bridge) = &advance_feature_bridge {
            bridge.advance_feature_step(id, step_id.to_string(), action.to_string());
        } else {
            show_error_banner(
                &app,
                "No se pudo actualizar el paso: la aplicación no está disponible",
            );
        }
    });

    let provision_feature_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_provision_feature(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_feature_id(&app) else {
            show_error_banner(&app, "Selecciona o guarda una feature");
            return;
        };
        if let Some(bridge) = &provision_feature_bridge {
            bridge.provision_feature(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo provisionar la feature: la aplicación no está disponible",
            );
        }
    });

    let preview_delete_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_preview_feature_delete(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_feature_id(&app) else {
            show_error_banner(&app, "Selecciona o guarda una feature");
            return;
        };
        if let Some(bridge) = &preview_delete_bridge {
            bridge.preview_feature_delete(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo preparar el borrado: la aplicación no está disponible",
            );
        }
    });

    let delete_feature_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_confirm_feature_delete(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_feature_id(&app) else {
            show_error_banner(&app, "Selecciona o guarda una feature");
            return;
        };
        let force_dirty = app.get_feature_force_dirty();
        if let Some(bridge) = &delete_feature_bridge {
            bridge.delete_feature(id, force_dirty);
        } else {
            show_error_banner(
                &app,
                "No se pudo borrar la feature: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_cancel_feature_delete(move || {
        if let Some(app) = weak.upgrade() {
            app.set_feature_delete_preview_visible(false);
            app.set_feature_force_dirty(false);
            app.set_feature_delete_warning("".into());
            app.set_feature_delete_entries(ModelRc::from(Rc::new(VecModel::from(
                Vec::<opentemplates_ui::FeatureDeleteEntryItem>::new(),
            ))));
        }
    });

    let launch_coordinator_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_launch_coordinator(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_feature_id(&app) else {
            show_error_banner(&app, "Selecciona o guarda una feature");
            return;
        };
        if let Some(bridge) = &launch_coordinator_bridge {
            bridge.launch_coordinator(id);
        } else {
            show_error_banner(
                &app,
                "No se pudo lanzar el coordinador: la aplicación no está disponible",
            );
        }
    });

    let approve_decomposition_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_approve_decomposition(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_feature_id(&app) else {
            show_error_banner(&app, "Selecciona o guarda una feature");
            return;
        };
        let content = app.get_coordinator_decomposition().to_string();
        if content.trim().is_empty() {
            show_error_banner(&app, "La descomposición está vacía");
            return;
        }
        if let Some(bridge) = &approve_decomposition_bridge {
            bridge.approve_decomposition(id, content);
        } else {
            show_error_banner(
                &app,
                "No se pudo aprobar la descomposición: la aplicación no está disponible",
            );
        }
    });

    let refresh_delegations_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_refresh_delegs(move || {
        if let Some(bridge) = &refresh_delegations_bridge {
            bridge.refresh_delegations();
        } else if let Some(app) = weak.upgrade() {
            show_error_banner(
                &app,
                "No se pudieron cargar las delegaciones: la aplicación no está disponible",
            );
        }
    });

    let create_delegation_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_create_delegation(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(workspace_id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let form = DelegationForm {
            parent_session: app.get_delegation_parent().to_string(),
            task: app.get_delegation_task().to_string(),
            context: app.get_delegation_context().to_string(),
            acceptance: app.get_delegation_acceptance().to_string(),
            agent: app.get_delegation_agent().to_string(),
            budget: app.get_delegation_budget().to_string(),
            model: app.get_delegation_model().to_string(),
        };
        if let Some(bridge) = &create_delegation_bridge {
            bridge.create_delegation(workspace_id, form);
        } else {
            show_error_banner(
                &app,
                "No se pudo crear la delegación: la aplicación no está disponible",
            );
        }
    });

    let refresh_races_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_refresh_races(move || {
        if let Some(bridge) = &refresh_races_bridge {
            bridge.refresh_races();
        } else if let Some(app) = weak.upgrade() {
            show_error_banner(
                &app,
                "No se pudieron cargar las carreras: la aplicación no está disponible",
            );
        }
    });

    let select_race_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_select_race(move |index| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        if index < 0 {
            return;
        }
        let Some(item) = app.get_races().row_data(index as usize) else {
            return;
        };
        app.set_selected_race_index(index);
        if let Some(bridge) = &select_race_bridge {
            bridge.select_race(item.id.to_string());
        } else {
            show_error_banner(
                &app,
                "No se pudo seleccionar la carrera: la aplicación no está disponible",
            );
        }
    });

    let create_race_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_create_race(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(workspace_id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let form = RaceForm {
            prompt: app.get_race_prompt().to_string(),
            models: app.get_race_models().to_string(),
            agent: app.get_race_agent().to_string(),
            use_worktrees: app.get_race_use_worktrees(),
        };
        if let Some(bridge) = &create_race_bridge {
            bridge.create_race(workspace_id, form);
        } else {
            show_error_banner(
                &app,
                "No se pudo crear la carrera: la aplicación no está disponible",
            );
        }
    });

    let estimate_race_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_estimate_race(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let prompt = app.get_race_prompt().to_string();
        let models = app.get_race_models().to_string();
        if let Some(bridge) = &estimate_race_bridge {
            bridge.estimate_race(prompt, models);
        } else {
            show_error_banner(
                &app,
                "No se pudo estimar el coste: la aplicación no está disponible",
            );
        }
    });

    let preview_winner_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_preview_race_winner(move |race_id, run_id| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        if let Some(bridge) = &preview_winner_bridge {
            bridge.preview_race_action(race_id.to_string(), run_id.to_string(), "winner".into());
        } else {
            show_error_banner(
                &app,
                "No se pudo preparar la acción: la aplicación no está disponible",
            );
        }
    });

    let preview_discard_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_preview_race_discard(move |race_id, run_id| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        if let Some(bridge) = &preview_discard_bridge {
            bridge.preview_race_action(race_id.to_string(), run_id.to_string(), "discard".into());
        } else {
            show_error_banner(
                &app,
                "No se pudo preparar la acción: la aplicación no está disponible",
            );
        }
    });

    let confirm_race_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_confirm_race_action(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let race_id = app.get_race_confirm_race().to_string();
        let run_id = app.get_race_confirm_run().to_string();
        let action = app.get_race_confirm_action().to_string();
        if race_id.is_empty() || run_id.is_empty() || action.is_empty() {
            show_error_banner(&app, "No hay ninguna acción de carrera pendiente");
            return;
        }
        if let Some(bridge) = &confirm_race_bridge {
            bridge.apply_race_action(race_id, run_id, action);
        } else {
            show_error_banner(
                &app,
                "No se pudo aplicar la acción: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_cancel_race_action(move || {
        if let Some(app) = weak.upgrade() {
            app.set_race_confirm_visible(false);
            app.set_race_confirm_title("".into());
            app.set_race_confirm_text("".into());
            app.set_race_confirm_race("".into());
            app.set_race_confirm_run("".into());
            app.set_race_confirm_action("".into());
        }
    });

    let open_terminal_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_open_terminal(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let (rows, cols) = match terminal_size_from_window(&app) {
            Ok(size) => size,
            Err(error) => {
                show_error_banner(&app, error);
                return;
            }
        };
        if let Some(bridge) = &open_terminal_bridge {
            bridge.open_terminal(id, rows, cols);
        } else {
            show_error_banner(
                &app,
                "No se pudo abrir la terminal: la aplicación no está disponible",
            );
        }
    });

    let restart_terminal_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_restart_terminal(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let (rows, cols) = match terminal_size_from_window(&app) {
            Ok(size) => size,
            Err(error) => {
                show_error_banner(&app, error);
                return;
            }
        };
        if let Some(bridge) = &restart_terminal_bridge {
            bridge.restart_terminal(id, rows, cols);
        } else {
            show_error_banner(
                &app,
                "No se pudo reiniciar la terminal: la aplicación no está disponible",
            );
        }
    });

    let close_terminal_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_close_terminal(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        if let Some(bridge) = &close_terminal_bridge {
            bridge.close_terminal(&id);
        } else {
            show_error_banner(
                &app,
                "No se pudo cerrar la terminal: la aplicación no está disponible",
            );
        }
    });

    let send_terminal_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_terminal_send_input(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let text = app.get_terminal_input().to_string();
        let mut bytes = text.into_bytes();
        bytes.push(b'\r');
        let result = send_terminal_bridge
            .as_ref()
            .map(|bridge| bridge.write_terminal_input(&id, &bytes))
            .unwrap_or_else(|| {
                Err("No se pudo enviar entrada a la terminal: la aplicación no está disponible"
                    .to_string())
            });
        match result {
            Ok(()) => app.set_terminal_input("".into()),
            Err(error) => show_error_banner(&app, error),
        }
    });

    let resize_terminal_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_terminal_resize(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let Some(id) = selected_workspace_id(&app) else {
            show_error_banner(&app, "Selecciona un workspace");
            return;
        };
        let (rows, cols) = match terminal_size_from_window(&app) {
            Ok(size) => size,
            Err(error) => {
                show_error_banner(&app, error);
                return;
            }
        };
        let result = resize_terminal_bridge
            .as_ref()
            .map(|bridge| bridge.resize_terminal(&id, rows, cols))
            .unwrap_or_else(|| {
                Err("No se pudo redimensionar la terminal: la aplicación no está disponible".into())
            });
        if let Err(error) = result {
            show_error_banner(&app, error);
        }
    });

    let probe_preview_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_probe_preview(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let url = match preview_ui::normalize_url(app.get_preview_url().as_str()) {
            Ok(url) => url,
            Err(error) => {
                app.set_preview_ready(false);
                app.set_preview_result_error(true);
                app.set_preview_result(error.clone().into());
                show_error_banner(&app, error);
                return;
            }
        };
        app.set_preview_url(url.clone().into());
        if let Some(bridge) = &probe_preview_bridge {
            bridge.probe_preview(url);
        } else {
            show_error_banner(
                &app,
                "No se pudo sondear el preview: la aplicación no está disponible",
            );
        }
    });

    let open_preview_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_open_preview_external(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let url = match preview_ui::normalize_url(app.get_preview_url().as_str()) {
            Ok(url) => url,
            Err(error) => {
                show_error_banner(&app, error);
                return;
            }
        };
        app.set_preview_url(url.clone().into());
        if let Some(bridge) = &open_preview_bridge {
            bridge.open_preview_external(url);
        } else {
            show_error_banner(
                &app,
                "No se pudo abrir el navegador: la aplicación no está disponible",
            );
        }
    });

    let start_preview_proxy_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_start_preview_proxy(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let url = match preview_ui::normalize_url(app.get_preview_url().as_str()) {
            Ok(url) => url,
            Err(error) => {
                app.set_preview_result_error(true);
                app.set_preview_result(error.clone().into());
                show_error_banner(&app, error);
                return;
            }
        };
        let origin = app.get_preview_app_origin().trim().to_string();
        if origin.is_empty() {
            show_error_banner(&app, "Indica el origen de la app para el proxy");
            return;
        }
        app.set_preview_url(url.clone().into());
        if let Some(bridge) = &start_preview_proxy_bridge {
            bridge.start_preview_proxy(url, origin);
        } else {
            show_error_banner(
                &app,
                "No se pudo iniciar el proxy: la aplicación no está disponible",
            );
        }
    });

    let stop_preview_proxy_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_stop_preview_proxy(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let token = app.get_preview_proxy_token().trim().to_string();
        if token.is_empty() {
            show_error_banner(&app, "No hay proxy de preview activo");
            return;
        }
        if let Some(bridge) = &stop_preview_proxy_bridge {
            bridge.stop_preview_proxy(token);
        } else {
            show_error_banner(
                &app,
                "No se pudo detener el proxy: la aplicación no está disponible",
            );
        }
    });

    let open_preview_proxy_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_open_preview_proxy(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let base_url = app.get_preview_proxy_base_url().trim().to_string();
        if base_url.is_empty() {
            show_error_banner(&app, "No hay proxy de preview activo");
            return;
        }
        if let Some(bridge) = &open_preview_proxy_bridge {
            bridge.open_preview_external(base_url);
        } else {
            show_error_banner(
                &app,
                "No se pudo abrir el proxy: la aplicación no está disponible",
            );
        }
    });

    let load_preview_media_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_load_preview_media(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let source = app.get_preview_media_source().trim().to_string();
        if source.is_empty() {
            show_error_banner(&app, "Escribe una ruta local o una URL http(s) de imagen");
            return;
        }
        if let Some(bridge) = &load_preview_media_bridge {
            bridge.load_preview_media(source);
        } else {
            show_error_banner(
                &app,
                "No se pudo cargar la imagen: la aplicación no está disponible",
            );
        }
    });

    let weak = app.as_weak();
    app.on_clear_preview_media(move || {
        if let Some(app) = weak.upgrade() {
            app.set_preview_media_image(slint::Image::default());
            app.set_preview_media_meta("".into());
            app.set_preview_media_result("".into());
            app.set_preview_media_visible(false);
        }
    });

    let preview_state = app_state.clone();
    let weak = app.as_weak();
    app.on_preview_appearance(move || {
        if let Some(app) = weak.upgrade() {
            let base = preview_state
                .as_ref()
                .map(|state| current_settings(state))
                .unwrap_or_default();
            let form = settings_form_from_window(&app);
            let preview = preview_settings(&base, &form);
            apply_appearance(&app, &preview);
        }
    });

    let open_palette_state = Rc::clone(&palette_state);
    let open_palette_app_state = app_state.clone();
    let open_palette_recent = Rc::clone(&recent_ids);
    let weak = app.as_weak();
    app.on_open_palette(move || {
        if let Some(app) = weak.upgrade() {
            open_palette(
                &app,
                &open_palette_state,
                open_palette_app_state.as_ref(),
                &open_palette_recent,
            );
        }
    });

    let close_palette_state = Rc::clone(&palette_state);
    let weak = app.as_weak();
    app.on_close_palette(move || {
        if let Some(app) = weak.upgrade() {
            close_palette(&app, &close_palette_state);
        }
    });

    let search_palette_state = Rc::clone(&palette_state);
    let search_app_state = app_state.clone();
    let search_recent = Rc::clone(&recent_ids);
    let weak = app.as_weak();
    app.on_palette_search(move |query| {
        if let Some(app) = weak.upgrade() {
            update_palette_query(
                &app,
                &search_palette_state,
                search_app_state.as_ref(),
                &search_recent,
                query.as_str(),
            );
        }
    });

    let activate_palette_state = Rc::clone(&palette_state);
    let activate_recent = Rc::clone(&recent_ids);
    let activate_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_palette_activate(move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let action = activate_palette_state.borrow().activate_selected();
        if let Some(action) = action {
            close_palette(&app, &activate_palette_state);
            dispatch_palette_action(&app, action, &activate_recent, activate_bridge.as_ref());
        }
    });

    let select_palette_state = Rc::clone(&palette_state);
    let weak = app.as_weak();
    app.on_palette_select(move |index| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let mut state = select_palette_state.borrow_mut();
        if index >= 0 && (index as usize) < state.commands.len() {
            state.selected = index;
            app.set_palette_selected_index(index);
        }
    });

    let key_palette_state = Rc::clone(&palette_state);
    let key_recent = Rc::clone(&recent_ids);
    let key_app_state = app_state.clone();
    let key_bridge = bridge.clone();
    let weak = app.as_weak();
    app.on_handle_key(move |text, control, meta, shift, alt| {
        let Some(app) = weak.upgrade() else {
            return false;
        };
        let key = palette_ui::key_from_event_text(text.as_str());
        if app.get_update_visible() {
            if key == "Escape" {
                app.invoke_update_dismiss();
            }
            return true;
        }
        if app.get_about_visible() {
            if key == "Escape" {
                app.invoke_close_about();
            }
            return true;
        }
        if app.get_overlay_visible() {
            if key == "Escape" {
                app.invoke_overlay_cancel();
            }
            return true;
        }
        if app.get_palette_visible() {
            if (control || meta) && key.eq_ignore_ascii_case("k") {
                close_palette(&app, &key_palette_state);
                return true;
            }
            if key == "Escape" {
                close_palette(&app, &key_palette_state);
                return true;
            }
            if key == "Enter" {
                app.invoke_palette_activate();
                return true;
            }
            let consumed = key_palette_state.borrow_mut().handle_navigation(&key);
            if consumed {
                render_palette(&app, &key_palette_state);
                return true;
            }
            return false;
        }
        if key == "Escape" && app.get_settings_visible() {
            app.invoke_close_settings();
            return true;
        }

        let event = palette_ui::shortcut_event(text.as_str(), control, meta, shift, alt);
        let settings = key_app_state
            .as_ref()
            .map(|state| current_settings(state))
            .unwrap_or_default();
        let overrides = palette_ui::shortcuts_from_settings(&settings);
        let Some(action_id) =
            palette_ui::shortcut_action(&event, &ShortcutContext::default(), &overrides)
        else {
            return false;
        };
        if action_id == "palette.open" {
            open_palette(
                &app,
                &key_palette_state,
                key_app_state.as_ref(),
                &key_recent,
            );
            return true;
        }
        let recent = key_recent.borrow().clone();
        let context = palette_ui::context_from_window(&app, &settings, recent);
        let Some(action) = palette_ui::action_for_shortcut(&context, &action_id) else {
            return false;
        };
        dispatch_palette_action(&app, action, &key_recent, key_bridge.as_ref())
    });

    if let Some(bridge) = &bridge {
        bridge.check_updates(false);
    }
    let result = app.run();
    if let Some(bridge) = &bridge {
        bridge.shutdown_terminals();
        bridge.shutdown_previews();
    }
    drop(bridge);
    drop(app);
    drop(runtime);
    result
}

fn apply_font_options(app: &AppWindow) {
    let items = |options: &[FontOption]| {
        options
            .iter()
            .map(|option| opentemplates_ui::FontChoiceItem {
                id: option.id.into(),
                label: option.label.into(),
            })
            .collect::<Vec<_>>()
    };
    app.set_settings_ui_font_options(ModelRc::from(Rc::new(VecModel::from(items(UI_FONTS)))));
    app.set_settings_code_font_options(ModelRc::from(Rc::new(VecModel::from(items(CODE_FONTS)))));
}

fn current_settings(state: &AppState) -> AppSettings {
    state
        .settings
        .lock()
        .map(|settings| settings.clone())
        .unwrap_or_default()
}

fn settings_form_from_window(app: &AppWindow) -> SettingsForm {
    SettingsForm {
        worktrees_root: app.get_settings_worktrees_root().to_string(),
        idle_minutes: app.get_settings_idle_minutes().to_string(),
        theme: app.get_settings_theme().to_string(),
        accent: app.get_settings_accent().to_string(),
        ui_font: app.get_settings_ui_font().to_string(),
        code_font: app.get_settings_code_font().to_string(),
        ui_scale: app.get_settings_ui_scale().to_string(),
        chat_scale: app.get_settings_chat_scale().to_string(),
        ui_weight: app.get_settings_ui_weight().to_string(),
        terminal_size: app.get_settings_terminal_size().to_string(),
        code_size: app.get_settings_code_size().to_string(),
        notifications: app.get_settings_notifications(),
        response_style: app.get_settings_response_style().to_string(),
        response_style_custom: app.get_settings_response_style_custom().to_string(),
        reasoning_variant: app.get_settings_reasoning_variant().to_string(),
    }
}

fn remember_recent(recent: &Rc<RefCell<Vec<String>>>, workspace_id: &str) {
    let mut ids = recent.borrow_mut();
    ids.retain(|id| id != workspace_id);
    ids.insert(0, workspace_id.to_string());
    ids.truncate(12);
}

fn palette_context_for_window(
    app: &AppWindow,
    app_state: Option<&Arc<AppState>>,
    recent: &Rc<RefCell<Vec<String>>>,
) -> opentemplates_ui::core::domain::palette::PaletteContext {
    let settings = app_state
        .map(|state| current_settings(state))
        .unwrap_or_default();
    let recent_ids = recent.borrow().clone();
    palette_ui::context_from_window(app, &settings, recent_ids)
}

fn render_palette(app: &AppWindow, state: &Rc<RefCell<PaletteState>>) {
    let state = state.borrow();
    let items = palette_ui::palette_items(&state.commands, palette_ui::platform_name());
    app.set_palette_items(ModelRc::from(Rc::new(VecModel::from(items))));
    app.set_palette_selected_index(state.selected);
}

fn open_palette(
    app: &AppWindow,
    state: &Rc<RefCell<PaletteState>>,
    app_state: Option<&Arc<AppState>>,
    recent: &Rc<RefCell<Vec<String>>>,
) {
    let context = palette_context_for_window(app, app_state, recent);
    {
        let mut state = state.borrow_mut();
        state.clear();
        state.refresh(context);
    }
    app.set_palette_query("".into());
    render_palette(app, state);
    app.set_palette_visible(true);
}

fn close_palette(app: &AppWindow, state: &Rc<RefCell<PaletteState>>) {
    app.set_palette_visible(false);
    state.borrow_mut().clear();
}

fn update_palette_query(
    app: &AppWindow,
    state: &Rc<RefCell<PaletteState>>,
    app_state: Option<&Arc<AppState>>,
    recent: &Rc<RefCell<Vec<String>>>,
    query: &str,
) {
    let context = palette_context_for_window(app, app_state, recent);
    {
        let mut state = state.borrow_mut();
        state.set_context(context);
        state.set_query(query);
    }
    render_palette(app, state);
}

fn select_workspace_by_id(
    app: &AppWindow,
    workspace_id: &str,
    recent: &Rc<RefCell<Vec<String>>>,
) -> bool {
    let workspaces = app.get_workspaces();
    for index in 0..workspaces.row_count() {
        if let Some(item) = workspaces.row_data(index)
            && item.id.as_str() == workspace_id {
                remember_recent(recent, workspace_id);
                app.invoke_select_workspace(index as i32);
                return true;
            }
    }
    false
}

fn dispatch_palette_action(
    app: &AppWindow,
    action: PaletteAction,
    recent: &Rc<RefCell<Vec<String>>>,
    bridge: Option<&UiBridge>,
) -> bool {
    match action {
        PaletteAction::Create => {
            app.set_settings_visible(false);
            app.set_active_tab("workspace".into());
            true
        }
        PaletteAction::Select { workspace_id } => {
            select_workspace_by_id(app, &workspace_id, recent)
        }
        PaletteAction::Cycle { workspace_id, .. } => workspace_id
            .map(|id| select_workspace_by_id(app, &id, recent))
            .unwrap_or(false),
        PaletteAction::OpenPalette => {
            app.invoke_open_palette();
            true
        }
        PaletteAction::Delegate { id } => dispatch_palette_delegate(app, &id, bridge),
        PaletteAction::Unknown { .. } => false,
    }
}

fn dispatch_palette_delegate(app: &AppWindow, id: &str, bridge: Option<&UiBridge>) -> bool {
    match id {
        "app.about" => {
            app.invoke_open_about();
            true
        }
        "workspace.settings" => {
            app.invoke_open_settings();
            true
        }
        "workspace.stop" => {
            app.invoke_stop_workspace();
            true
        }
        "workspace.delete" => {
            app.invoke_request_overlay(overlays::DELETE_WORKSPACE.into());
            true
        }
        "session.new" => {
            app.set_settings_visible(false);
            app.set_active_tab("chat".into());
            app.invoke_new_chat_session();
            true
        }
        "session.stop" => {
            let Some(workspace_id) = selected_workspace_id(app) else {
                show_error_banner(app, "Selecciona un workspace");
                return false;
            };
            let session_id = app.get_chat_selected_session().trim().to_string();
            if session_id.is_empty() {
                show_error_banner(app, "Selecciona o crea una sesión antes de parar el turno");
                return false;
            }
            let Some(bridge) = bridge else {
                show_error_banner(
                    app,
                    "No se pudo parar el turno: la aplicación no está disponible",
                );
                return false;
            };
            bridge.stop_chat_turn(workspace_id, session_id);
            true
        }
        "session.export" | "session.export-markdown" => {
            let format = if id == "session.export-markdown" {
                "markdown"
            } else {
                "json"
            };
            export_palette_session(app, bridge, format)
        }
        "session.goal" => {
            app.set_settings_visible(false);
            app.set_active_tab("chat".into());
            app.set_chat_goal_editing(true);
            app.invoke_open_chat();
            true
        }
        "panel.sessions" => {
            app.set_settings_visible(false);
            app.set_active_tab("chat".into());
            app.set_chat_sessions_visible(!app.get_chat_sessions_visible());
            app.invoke_open_chat();
            true
        }
        "panel.workspace" => {
            app.set_settings_visible(false);
            app.set_active_tab("workspace".into());
            true
        }
        "panel.files" => {
            app.set_settings_visible(false);
            app.set_active_tab("chat".into());
            app.set_dock_tab("archivos".into());
            app.set_dock_open(true);
            true
        }
        "panel.chat" => {
            app.set_settings_visible(false);
            app.set_active_tab("chat".into());
            app.invoke_open_chat();
            true
        }
        "panel.diff" => {
            app.set_settings_visible(false);
            app.set_active_tab("chat".into());
            app.set_dock_tab("cambios".into());
            app.set_dock_open(true);
            app.set_changes_diff_staged(false);
            app.invoke_open_changes();
            true
        }
        "panel.features" => {
            app.set_settings_visible(false);
            app.set_active_tab("features".into());
            app.invoke_refresh_features();
            true
        }
        "panel.delegations" => {
            app.set_settings_visible(false);
            app.set_active_tab("delegaciones".into());
            app.invoke_refresh_delegs();
            true
        }
        "panel.race" | "race.launch" => {
            app.set_settings_visible(false);
            app.set_active_tab("race".into());
            app.invoke_refresh_races();
            true
        }
        "panel.terminal" => {
            app.set_settings_visible(false);
            app.set_active_tab("chat".into());
            app.set_dock_tab("terminal".into());
            app.set_dock_open(true);
            app.invoke_open_terminal();
            true
        }
        "panel.preview" => {
            app.set_settings_visible(false);
            app.set_active_tab("chat".into());
            app.set_dock_tab("preview".into());
            app.set_dock_open(true);
            app.invoke_probe_preview();
            true
        }
        "panel.toggle" => {
            app.set_dock_open(!app.get_dock_open());
            true
        }
        "panel.close" => {
            if app.get_update_visible() {
                app.invoke_update_dismiss();
                true
            } else if app.get_about_visible() {
                app.invoke_close_about();
                true
            } else if app.get_overlay_visible() {
                app.invoke_overlay_cancel();
                true
            } else if app.get_palette_visible() {
                app.invoke_close_palette();
                true
            } else if app.get_settings_visible() {
                app.invoke_close_settings();
                true
            } else if app.get_feature_delete_preview_visible() {
                app.set_feature_delete_preview_visible(false);
                true
            } else if app.get_race_confirm_visible() {
                app.set_race_confirm_visible(false);
                true
            } else if app.get_dock_open() {
                app.set_dock_open(false);
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

fn export_palette_session(app: &AppWindow, bridge: Option<&UiBridge>, format: &str) -> bool {
    let Some(workspace_id) = selected_workspace_id(app) else {
        show_error_banner(app, "Selecciona un workspace");
        return false;
    };
    let session_id = app.get_chat_selected_session().trim().to_string();
    if session_id.is_empty() {
        show_error_banner(app, "Abre una sesión para poder exportarla.");
        return false;
    }
    let Some(bridge) = bridge else {
        show_error_banner(
            app,
            "No se pudo exportar la sesión: la aplicación no está disponible",
        );
        return false;
    };
    let title = chat_session_title(app, &session_id);
    bridge.export_chat_session(workspace_id, session_id, title, format.to_string());
    true
}

fn chat_session_title(app: &AppWindow, session_id: &str) -> String {
    let model = app.get_chat_sessions();
    for index in 0..model.row_count() {
        if let Some(item) = model.row_data(index)
            && item.id.as_str() == session_id
        {
            return item.title.to_string();
        }
    }
    String::new()
}

fn workspace_delete_context(
    state: Option<&Arc<AppState>>,
    app: &AppWindow,
) -> OverlayContext {
    let Some(state) = state else {
        return OverlayContext::default();
    };
    let Some(id) = selected_workspace_id(app) else {
        return OverlayContext::default();
    };
    let Ok(workspaces) = state.workspaces.lock() else {
        return OverlayContext::default();
    };
    workspaces
        .iter()
        .find(|workspace| workspace.id == id)
        .map(workspace_delete_overlay_context)
        .unwrap_or_default()
}

fn workspace_delete_overlay_context(workspace: &Workspace) -> OverlayContext {
    OverlayContext {
        name: workspace.name.clone(),
        worktree: workspace.mode == WorkspaceMode::Worktree,
        branch: workspace.branch.clone().unwrap_or_default(),
        ..OverlayContext::default()
    }
}

fn reset_feature_editor(app: &AppWindow) {
    app.set_selected_feature_index(-1);
    app.set_feature_id("".into());
    app.set_feature_name("".into());
    app.set_feature_kind("feature".into());
    app.set_feature_brief("".into());
    app.set_feature_instructions("".into());
    app.set_feature_root_name("".into());
    app.set_feature_root_path("".into());
    app.set_feature_targets("".into());
    app.set_feature_artifact_name("".into());
    app.set_feature_artifact_content("".into());
    app.set_feature_result("".into());
    app.set_feature_result_is_error(false);
    app.set_feature_delete_preview_visible(false);
    app.set_feature_force_dirty(false);
    app.set_feature_delete_dirty_required(false);
    app.set_feature_delete_warning("".into());
    app.set_feature_steps(ModelRc::from(Rc::new(VecModel::from(
        Vec::<opentemplates_ui::FeatureStepItem>::new(),
    ))));
    app.set_feature_artifacts(ModelRc::from(Rc::new(VecModel::from(
        Vec::<opentemplates_ui::FeatureArtifactItem>::new(),
    ))));
    app.set_feature_delete_entries(ModelRc::from(Rc::new(VecModel::from(
        Vec::<opentemplates_ui::FeatureDeleteEntryItem>::new(),
    ))));
    app.set_coordinator_prompt("".into());
    app.set_coordinator_status("".into());
    app.set_coordinator_decomposition("".into());
    app.set_coordinator_preview("".into());
    app.set_coordinator_preview_ok(false);
    app.set_coordinator_can_launch(false);
    app.set_coordinator_session_id("".into());
}

fn feature_form_from_window(app: &AppWindow) -> FeatureForm {
    FeatureForm {
        id: app.get_feature_id().to_string(),
        name: app.get_feature_name().to_string(),
        kind: app.get_feature_kind().to_string(),
        brief: app.get_feature_brief().to_string(),
        instructions: app.get_feature_instructions().to_string(),
        root_name: app.get_feature_root_name().to_string(),
        root_path: app.get_feature_root_path().to_string(),
        targets: app.get_feature_targets().to_string(),
    }
}

fn profile_form_from_window(app: &AppWindow) -> ProfileForm {
    ProfileForm {
        id: app.get_profile_id().to_string(),
        name: app.get_profile_name().to_string(),
        description: app.get_profile_description().to_string(),
        model: app.get_profile_model().to_string(),
        models: app.get_profile_models().to_string(),
    }
}

fn subprofile_form_from_window(app: &AppWindow) -> SubprofileForm {
    SubprofileForm {
        id: app.get_subprofile_id().to_string(),
        name: app.get_subprofile_name().to_string(),
        repo_id: app.get_subprofile_repo().to_string(),
        instructions: app.get_subprofile_instructions().to_string(),
    }
}

fn agents_fallback(app: &AppWindow, scope: &str) -> Option<String> {
    match scope.trim() {
        "perfil" | "profile" => selected_profile_id(app),
        "repo" => selected_repo_id(app),
        _ => None,
    }
}

fn selected_profile_id(app: &AppWindow) -> Option<String> {
    let index = app.get_selected_profile_index();
    if index < 0 {
        return None;
    }
    app.get_profiles()
        .row_data(index as usize)
        .map(|profile| profile.id.to_string())
        .filter(|id| !id.is_empty())
}

fn selected_subprofile_id(app: &AppWindow) -> Option<String> {
    let index = app.get_selected_subprofile_index();
    if index < 0 {
        return None;
    }
    app.get_subprofiles()
        .row_data(index as usize)
        .map(|subprofile| subprofile.id.to_string())
        .filter(|id| !id.is_empty())
}

fn selected_repo_name(app: &AppWindow) -> String {
    let Some(id) = selected_repo_id(app) else {
        return String::new();
    };
    let repos = app.get_repos();
    for index in 0..repos.row_count() {
        if let Some(repo) = repos.row_data(index)
            && repo.id.as_str() == id.as_str()
        {
            return repo.name.to_string();
        }
    }
    String::new()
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

fn terminal_size_from_window(app: &AppWindow) -> Result<(u16, u16), String> {
    terminal_ui::parse_terminal_size(
        app.get_terminal_rows_text().as_str(),
        app.get_terminal_cols_text().as_str(),
    )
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
    fn mapea_contexto_de_borrado_de_workspace_a_worktree_y_rama() {
        let mut ws = workspace("w1", "Demo", WorkspaceMode::Worktree);
        ws.branch = Some("feat/x".into());
        let context = workspace_delete_overlay_context(&ws);
        assert_eq!(context.name, "Demo");
        assert!(context.worktree);
        assert_eq!(context.branch, "feat/x");

        let adhoc = workspace_delete_overlay_context(&workspace(
            "w2",
            "Suelto",
            WorkspaceMode::Adhoc,
        ));
        assert!(!adhoc.worktree);
        assert_eq!(adhoc.name, "Suelto");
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
