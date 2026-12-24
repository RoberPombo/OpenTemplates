mod artifacts;
mod bootstrap;
mod bootstrap_candidates;
mod catalog_http;
mod catalog_store;
mod commands;
mod config;
mod context;
mod context_gc;
mod context_lifecycle;
mod feature_delete;
mod feature_runner;
mod features;
mod gh;
mod git;
mod issue;
mod library;
mod mcp_catalog;
mod model;
mod plugin_catalog;
mod preview;
mod preview_proxy;
mod process;
mod profiles;
mod resources;
mod runner;
mod server;
mod skill_catalog;
mod state;
mod store;

use std::path::Path;

use tauri::Manager;

use state::AppState;

/// Identificador con el que se publicó la app antes de llamarse OpenTemplates.
const LEGACY_IDENTIFIER: &str = "com.alukard.openconf";

/// Mueve el directorio de datos de la versión anterior al actual la primera vez
/// que arranca con el identificador nuevo, para no perder workspaces ni ajustes.
fn migrate_legacy_data_dir(data_dir: &Path) {
    if data_dir.exists() {
        return;
    }
    let Some(parent) = data_dir.parent() else {
        return;
    };
    let legacy = parent.join(LEGACY_IDENTIFIER);
    if !legacy.is_dir() {
        return;
    }
    if let Err(err) = std::fs::rename(&legacy, data_dir) {
        eprintln!(
            "[opentemplates] no se pudo migrar {} a {}: {err}",
            legacy.display(),
            data_dir.display()
        );
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            catalog_http::ensure_tls_provider();
            let data_dir = app.path().app_data_dir()?;
            migrate_legacy_data_dir(&data_dir);
            std::fs::create_dir_all(&data_dir)?;
            app.manage(AppState::load(data_dir));
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                context_lifecycle::supervise(handle).await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::list_library,
            commands::list_mcps,
            commands::list_skills,
            commands::list_available_models,
            commands::list_repos,
            commands::add_repo,
            commands::detect_bootstrap_candidates,
            commands::refresh_repo,
            commands::update_repo_profile,
            commands::remove_repo,
            commands::list_features,
            commands::save_feature,
            commands::delete_feature,
            commands::feature_delete_preview,
            commands::provision_feature,
            commands::feature_artifacts,
            commands::write_feature_artifact,
            feature_runner::start_feature_runner,
            feature_runner::start_feature_step_runner,
            feature_runner::feature_runner_status,
            feature_runner::feature_profile_status,
            feature_runner::update_feature_target_profile,
            feature_runner::stop_feature_runner,
            feature_runner::feature_instructions,
            feature_runner::save_feature_instructions,
            feature_runner::save_feature_agents_layer,
            skill_catalog::skill_catalog_sources,
            skill_catalog::save_skill_catalog_sources,
            skill_catalog::restore_skill_catalog_sources,
            skill_catalog::skill_catalog_scan,
            skill_catalog::skill_catalog_install,
            mcp_catalog::mcp_catalog_sources,
            mcp_catalog::save_mcp_catalog_sources,
            mcp_catalog::restore_mcp_catalog_sources,
            mcp_catalog::mcp_catalog_scan,
            mcp_catalog::mcp_catalog_install,
            plugin_catalog::plugin_catalog_sources,
            plugin_catalog::save_plugin_catalog_sources,
            plugin_catalog::restore_plugin_catalog_sources,
            plugin_catalog::plugin_catalog_scan,
            plugin_catalog::plugin_catalog_install,
            commands::list_profiles,
            commands::list_provider_ids,
            commands::save_profile,
            commands::duplicate_profile,
            commands::delete_profile,
            commands::profile_agents_md,
            commands::save_profile_agents_md,
            commands::profile_global_agents_md,
            commands::save_profile_global_agents_md,
            commands::machine_agents_md,
            commands::save_machine_agents_md,
            commands::repo_agents_md,
            commands::save_repo_agents_md,
            commands::list_subprofiles,
            commands::save_subprofile,
            commands::delete_subprofile,
            commands::create_workspace,
            commands::update_workspace,
            commands::set_workspace_disabled,
            commands::reapply_profile,
            commands::update_workspace_profile,
            commands::worktree_md,
            commands::save_worktree_md,
            commands::delete_workspace,
            commands::start_workspace,
            commands::start_profile,
            commands::stop_workspace,
            commands::workspace_status,
            commands::context_runtime_status,
            commands::context_lease_set,
            commands::context_candidates,
            commands::delete_contexts,
            commands::worktree_status,
            commands::repair_workspace,
            commands::workspace_log,
            commands::git_status,
            commands::git_stage,
            commands::git_unstage,
            commands::git_diff,
            commands::git_merge_worktree,
            commands::git_commit,
            commands::git_push,
            commands::git_commits,
            commands::gh_status,
            commands::gh_pr_view,
            commands::gh_pr_checks,
            commands::gh_pr_create,
            commands::gh_issue_list,
            commands::resources,
            commands::get_settings,
            commands::save_settings,
            commands::write_text_file,
            commands::read_text_file,
            commands::begin_session_file,
            commands::preview_probe,
            commands::open_external,
            commands::preview_proxy_start,
            commands::preview_proxy_stop,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if matches!(event, tauri::RunEvent::Exit)
                && let Some(state) = app_handle.try_state::<AppState>()
            {
                state.kill_all();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "opentemplates-lib-{label}-{}",
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn migra_el_directorio_de_datos_anterior() {
        let root = temp_root("migra");
        let legacy = root.join(LEGACY_IDENTIFIER);
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("workspaces.json"), "[]").unwrap();

        let data_dir = root.join("com.alukard.opentemplates");
        migrate_legacy_data_dir(&data_dir);

        assert!(data_dir.join("workspaces.json").exists());
        assert!(!legacy.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn no_toca_el_directorio_actual_si_ya_existe() {
        let root = temp_root("existente");
        let legacy = root.join(LEGACY_IDENTIFIER);
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("workspaces.json"), "[\"viejo\"]").unwrap();
        let data_dir = root.join("com.alukard.opentemplates");
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::write(data_dir.join("workspaces.json"), "[\"nuevo\"]").unwrap();

        migrate_legacy_data_dir(&data_dir);

        assert_eq!(
            std::fs::read_to_string(data_dir.join("workspaces.json")).unwrap(),
            "[\"nuevo\"]"
        );
        assert!(legacy.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
