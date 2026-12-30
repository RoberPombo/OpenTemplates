//! Arranque real de la app: estado compartido, runtime Tokio y tarea de
//! supervisión de contextos.

use std::path::PathBuf;
use std::sync::Arc;

use crate::core::boot;
use crate::core::catalog_http;
use crate::core::commands::library;
use crate::core::context_lifecycle;
use crate::core::model::Bootstrap;
use crate::core::state::AppState;

pub struct AppRuntime {
    runtime: tokio::runtime::Runtime,
    state: Arc<AppState>,
    bootstrap: Bootstrap,
}

impl AppRuntime {
    /// Resuelve el data dir real de la plataforma, carga el estado y arranca
    /// la supervisión de contextos.
    pub fn start() -> Result<Self, String> {
        catalog_http::ensure_tls_provider();
        let data_dir = boot::prepare_data_dir()?;
        Self::start_in(data_dir)
    }

    /// Variante con un data dir explícito (tests y arranques controlados).
    pub fn start_in(data_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&data_dir)
            .map_err(|err| format!("No se pudo crear {}: {err}", data_dir.display()))?;
        let state = Arc::new(AppState::load(data_dir));
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|err| format!("No se pudo crear el runtime de Tokio: {err}"))?;
        let supervise_state = Arc::clone(&state);
        runtime.spawn(async move {
            context_lifecycle::supervise(supervise_state).await;
        });
        let bootstrap = library::bootstrap(&state);
        Ok(Self {
            runtime,
            state,
            bootstrap,
        })
    }

    pub fn state(&self) -> &Arc<AppState> {
        &self.state
    }

    pub fn bootstrap(&self) -> &Bootstrap {
        &self.bootstrap
    }

    pub fn tokio(&self) -> &tokio::runtime::Runtime {
        &self.runtime
    }
}

impl Drop for AppRuntime {
    fn drop(&mut self) {
        self.state.kill_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{Workspace, WorkspaceMode};
    use crate::core::store;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-runtime-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn arranca_y_carga_el_bootstrap_desde_el_data_dir() {
        let dir = temp_dir("bootstrap");
        store::save_workspaces(
            &dir,
            &[Workspace {
                id: "w1".into(),
                name: "Workspaces".into(),
                project_path: dir.join("proyecto").to_string_lossy().to_string(),
                mode: WorkspaceMode::Adhoc,
                ..Workspace::default()
            }],
        )
        .unwrap();

        let runtime = AppRuntime::start_in(dir.clone()).unwrap();

        assert_eq!(runtime.state().data_dir, dir);
        assert_eq!(runtime.bootstrap().workspaces.len(), 1);
        assert_eq!(runtime.bootstrap().workspaces[0].name, "Workspaces");
        assert_eq!(runtime.bootstrap().data_dir, dir.to_string_lossy());
        drop(runtime);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
