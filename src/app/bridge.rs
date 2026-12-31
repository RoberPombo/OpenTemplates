//! Puente entre la UI Slint y las acciones asíncronas del núcleo.
//!
//! Las acciones corren en el runtime Tokio de `AppRuntime`. El resultado se
//! entrega al hilo de UI con `slint::invoke_from_event_loop` (el canal del
//! bucle de eventos de Slint) y un `Weak<AppWindow>`: si la ventana ya se cerró
//! el resultado se descarta y nunca se tocan propiedades desde otro hilo.

use std::future::Future;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};

use slint::{ComponentHandle, ModelRc, VecModel, Weak};

use crate::AppWindow;
use crate::core::commands::library;
use crate::core::model::Bootstrap;
use crate::core::state::AppState;

use super::create::{CreatedWorkspace, create_adhoc_workspace, create_repo_workspace};
use super::notices::{NoticeEvent, NoticeState};
use super::repos::{add_repo, remove_repo, update_repo_profile};
use super::runtime::AppRuntime;
use super::view::{repo_items, resolve_selection, workspace_items};

#[derive(Clone)]
pub struct UiBridge {
    handle: tokio::runtime::Handle,
    state: Arc<AppState>,
    window: Weak<AppWindow>,
    notices: Arc<Mutex<NoticeState>>,
}

impl UiBridge {
    /// Crea el puente y aplica el bootstrap inicial a la ventana. Debe
    /// llamarse desde el hilo de UI.
    pub fn new(runtime: &AppRuntime, window: &AppWindow) -> Self {
        let bridge = Self {
            handle: runtime.tokio().handle().clone(),
            state: Arc::clone(runtime.state()),
            window: window.as_weak(),
            notices: Arc::new(Mutex::new(NoticeState::default())),
        };
        bridge.apply_bootstrap(runtime.bootstrap());
        bridge
    }

    /// Vuelca workspaces y avisos de un bootstrap en la ventana. Solo para el
    /// hilo de UI.
    pub fn apply_bootstrap(&self, bootstrap: &Bootstrap) {
        let Some(app) = self.window.upgrade() else {
            return;
        };
        apply_bootstrap_to_window(&app, bootstrap, &self.notices);
    }

    /// Cierra el banner de avisos. Solo para el hilo de UI.
    pub fn dismiss_notice(&self) {
        let Some(app) = self.window.upgrade() else {
            return;
        };
        let mut state = lock_notices(&self.notices);
        state.apply(NoticeEvent::Dismiss);
        render_notice(&app, &state);
    }

    /// Crea un workspace adhoc en Tokio (fuera del hilo de Slint), refresca la
    /// lista desde el bootstrap y selecciona el nuevo.
    pub fn create_workspace(&self, name: String, folder: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || create_adhoc_workspace(&state, &name, &folder))
                    .await
                    .map_err(|err| format!("No se pudo crear el workspace: {err}"))?
            },
            move |app, created| {
                apply_created_workspace_to_window(app, &created, &notices);
                app.set_new_name("".into());
                app.set_new_folder("".into());
            },
        );
    }

    /// Crea un workspace principal o worktree a partir de un repositorio.
    pub fn create_repo_workspace(&self, name: String, repo_id: String, mode: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    create_repo_workspace(&state, &name, &repo_id, &mode)
                })
                .await
                .map_err(|err| format!("No se pudo crear el workspace: {err}"))?
            },
            move |app, created| {
                apply_created_workspace_to_window(app, &created, &notices);
                app.set_new_name("".into());
                app.set_new_folder("".into());
            },
        );
    }

    /// Añade un repositorio por ruta y refresca listas y avisos.
    pub fn add_repo(&self, path: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || add_repo(&state, &path))
                    .await
                    .map_err(|err| format!("No se pudo añadir el repositorio: {err}"))?
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
                app.set_repo_path("".into());
            },
        );
    }

    /// Quita un repositorio y refresca listas y avisos.
    pub fn remove_repo(&self, id: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || remove_repo(&state, &id))
                    .await
                    .map_err(|err| format!("No se pudo quitar el repositorio: {err}"))?
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
            },
        );
    }

    /// Asigna o quita el perfil de un repositorio y refresca listas y avisos.
    pub fn update_repo_profile(&self, id: String, profile_id: Option<String>) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    update_repo_profile(&state, &id, profile_id.as_deref())
                })
                .await
                .map_err(|err| format!("No se pudo actualizar el perfil: {err}"))?
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
                app.set_repo_profile("".into());
            },
        );
    }

    /// Relanza el bootstrap en Tokio (fuera del hilo de Slint) y actualiza la
    /// lista de workspaces y los avisos cuando termina.
    pub fn refresh(&self) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || library::bootstrap(&state))
                    .await
                    .map_err(|err| format!("No se pudo actualizar el estado: {err}"))
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
            },
        );
    }

    /// Lanza una acción en el runtime Tokio. `on_ok` se ejecuta en el hilo de
    /// UI con la ventana viva; los errores se muestran en el banner.
    pub fn spawn<Fut, T, C>(&self, action: Fut, on_ok: C)
    where
        Fut: Future<Output = Result<T, String>> + Send + 'static,
        T: Send + 'static,
        C: FnOnce(&AppWindow, T) + Send + 'static,
    {
        let weak = self.window.clone();
        let notices = Arc::clone(&self.notices);
        self.handle.spawn(async move {
            let outcome = action.await;
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else {
                    return;
                };
                match outcome {
                    Ok(value) => on_ok(&app, value),
                    Err(error) => {
                        let mut state = lock_notices(&notices);
                        state.apply(NoticeEvent::ActionFailed(error));
                        render_notice(&app, &state);
                    }
                }
            });
        });
    }
}

/// Muestra un error de arranque aunque no haya llegado a existir `AppRuntime`.
pub fn show_error_banner(window: &AppWindow, message: impl Into<String>) {
    let mut state = NoticeState::default();
    state.apply(NoticeEvent::ActionFailed(message.into()));
    render_notice(window, &state);
}

fn apply_bootstrap_to_window(app: &AppWindow, bootstrap: &Bootstrap, notices: &Mutex<NoticeState>) {
    let items = workspace_items(bootstrap);
    let selected = resolve_selection(app.get_selected_index(), items.len());
    let repos = repo_items(bootstrap);
    let selected_repo = resolve_selection(app.get_selected_repo_index(), repos.len());
    apply_state_to_window(
        app,
        bootstrap,
        items,
        selected,
        repos,
        selected_repo,
        notices,
    );
}

fn apply_created_workspace_to_window(
    app: &AppWindow,
    created: &CreatedWorkspace,
    notices: &Mutex<NoticeState>,
) {
    let items = workspace_items(&created.bootstrap);
    let selected = resolve_selection(created.selected_index, items.len());
    let repos = repo_items(&created.bootstrap);
    let selected_repo = resolve_selection(app.get_selected_repo_index(), repos.len());
    apply_state_to_window(
        app,
        &created.bootstrap,
        items,
        selected,
        repos,
        selected_repo,
        notices,
    );
}

#[allow(clippy::too_many_arguments)]
fn apply_state_to_window(
    app: &AppWindow,
    bootstrap: &Bootstrap,
    items: Vec<crate::WorkspaceItem>,
    selected: i32,
    repos: Vec<crate::RepoItem>,
    selected_repo: i32,
    notices: &Mutex<NoticeState>,
) {
    app.set_workspaces(ModelRc::from(Rc::new(VecModel::from(items))));
    app.set_selected_index(selected);
    app.set_repos(ModelRc::from(Rc::new(VecModel::from(repos))));
    app.set_selected_repo_index(selected_repo);

    let mut state = lock_notices(notices);
    state.apply(NoticeEvent::Bootstrap {
        error: bootstrap.error.clone(),
        notices: bootstrap.notices.clone(),
    });
    render_notice(app, &state);
}

fn render_notice(app: &AppWindow, state: &NoticeState) {
    app.set_notice_visible(state.is_visible());
    app.set_notice_text(state.text().into());
    app.set_notice_is_error(state.is_error());
}

fn lock_notices(notices: &Mutex<NoticeState>) -> MutexGuard<'_, NoticeState> {
    notices
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
