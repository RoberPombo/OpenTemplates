//! Ciclo de vida de workspaces desde la UI: snapshot de estados, arranque,
//! parada y log. Los tests usan datos temporales y handles falsos, sin
//! arrancar opencode.

use crate::core::commands::{library, lifecycle};
use crate::core::model::{Bootstrap, ContextRuntimeInfo};
use crate::core::state::AppState;

use super::view::workspace_items_with_runtime;

pub struct LifecycleSnapshot {
    pub bootstrap: Bootstrap,
    pub runtime: Vec<ContextRuntimeInfo>,
}

impl LifecycleSnapshot {
    pub fn workspace_items(&self) -> Vec<crate::WorkspaceItem> {
        workspace_items_with_runtime(&self.bootstrap, &self.runtime)
    }
}

/// Refresca lista, estado activo (`workspace_status`) y estados runtime
/// (`arrancando`/`suspendido`).
pub fn refresh_snapshot(state: &AppState) -> Result<LifecycleSnapshot, String> {
    let running = lifecycle::workspace_status(state)?;
    let runtime = lifecycle::context_runtime_status(state)?;
    let mut bootstrap = library::bootstrap(state);
    bootstrap.running = running;
    Ok(LifecycleSnapshot { bootstrap, runtime })
}

pub async fn start_workspace(state: &AppState, id: &str) -> Result<LifecycleSnapshot, String> {
    lifecycle::start_workspace(state, id.to_string()).await?;
    refresh_snapshot(state)
}

pub async fn stop_workspace(state: &AppState, id: &str) -> Result<LifecycleSnapshot, String> {
    lifecycle::stop_workspace(state, id.to_string()).await?;
    refresh_snapshot(state)
}

pub fn workspace_log(state: &AppState, id: &str, lines: Option<usize>) -> String {
    lifecycle::workspace_log(state, id.to_string(), lines)
}

pub fn log_lines(state: &AppState, id: &str) -> String {
    workspace_log(state, id, Some(200))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{Workspace, WorkspaceMode};
    use crate::core::server::ServerHandle;
    use crate::core::store;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-lifecycle-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn workspace(id: &str, name: &str, project_path: &str) -> Workspace {
        Workspace {
            id: id.into(),
            name: name.into(),
            project_path: project_path.into(),
            mode: WorkspaceMode::Adhoc,
            ..Workspace::default()
        }
    }

    #[test]
    fn refresca_lista_con_estado_arrancando_suspendido_y_parado() {
        let root = temp_dir("estado");
        let data_dir = root.join("data");
        let project = root.join("proyecto");
        fs::create_dir_all(&project).unwrap();
        let project_path = project.to_string_lossy().to_string();
        store::save_workspaces(
            &data_dir,
            &[
                workspace("a1", "Arrancando", &project_path),
                workspace("b2", "Suspendido", &project_path),
                workspace("c3", "Parado", &project_path),
            ],
        )
        .unwrap();

        let state = AppState::load(data_dir.clone());
        {
            let mut servers = state.servers.lock().unwrap();
            let mut starting = ServerHandle::starting("hash-start");
            starting.workspaces = vec!["a1".into()];
            servers.insert("hash-start".into(), starting);
            servers.insert(
                "hash-susp".into(),
                ServerHandle::suspended(
                    "hash-susp",
                    vec!["b2".into()],
                    Vec::new(),
                    None,
                    None,
                    None,
                ),
            );
        }

        let snapshot = refresh_snapshot(&state).unwrap();
        let items = snapshot.workspace_items();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].id, "a1");
        assert_eq!(items[0].state, "arrancando");
        assert_eq!(items[1].id, "b2");
        assert_eq!(items[1].state, "suspendido");
        assert_eq!(items[2].id, "c3");
        assert_eq!(items[2].state, "parado");

        // El refresco conserva los contextos suspendidos (no los borra como si
        // fueran procesos muertos).
        let snapshot = refresh_snapshot(&state).unwrap();
        let items = snapshot.workspace_items();
        assert_eq!(items[1].state, "suspendido");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn parar_un_workspace_suspendido_lo_deja_parado_al_refrescar() {
        let root = temp_dir("parar");
        let data_dir = root.join("data");
        let project = root.join("proyecto");
        fs::create_dir_all(&project).unwrap();
        store::save_workspaces(
            &data_dir,
            &[workspace("b2", "Suspendido", &project.to_string_lossy())],
        )
        .unwrap();

        let state = AppState::load(data_dir.clone());
        {
            let mut servers = state.servers.lock().unwrap();
            servers.insert(
                "hash-susp".into(),
                ServerHandle::suspended(
                    "hash-susp",
                    vec!["b2".into()],
                    Vec::new(),
                    None,
                    None,
                    None,
                ),
            );
        }

        let snapshot = stop_workspace(&state, "b2").await.unwrap();
        let items = snapshot.workspace_items();
        assert_eq!(items[0].state, "parado");
        assert!(
            !state
                .servers
                .lock()
                .unwrap()
                .values()
                .any(|handle| handle.workspaces.iter().any(|id| id == "b2"))
        );

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn arrancar_un_workspace_inexistente_falla_sin_tocar_la_lista() {
        let root = temp_dir("inexistente");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());

        let error = match start_workspace(&state, "no-existe").await {
            Ok(_) => panic!("no debería arrancar un workspace inexistente"),
            Err(error) => error,
        };

        assert!(error.contains("no existe"), "{error}");
        let snapshot = refresh_snapshot(&state).unwrap();
        assert!(snapshot.workspace_items().is_empty());
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn lee_las_ultimas_lineas_del_log_del_workspace() {
        let root = temp_dir("log");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());
        let log_dir = data_dir.join("workspaces").join("a1").join("logs");
        fs::create_dir_all(&log_dir).unwrap();
        fs::write(log_dir.join("server.log"), "uno\ndos\ntres\n").unwrap();

        assert_eq!(workspace_log(&state, "a1", Some(2)), "dos\ntres");
        assert_eq!(log_lines(&state, "a1"), "uno\ndos\ntres");
        assert_eq!(workspace_log(&state, "no-valido!", Some(2)), "");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
