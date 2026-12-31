//! Puente entre la UI Slint y las acciones asíncronas del núcleo.
//!
//! Las acciones corren en el runtime Tokio de `AppRuntime`. El resultado se
//! entrega al hilo de UI con `slint::invoke_from_event_loop` (el canal del
//! bucle de eventos de Slint) y un `Weak<AppWindow>`: si la ventana ya se cerró
//! el resultado se descarta y nunca se tocan propiedades desde otro hilo.

use std::future::Future;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};

use slint::{ComponentHandle, Model as _, ModelRc, VecModel, Weak};

use crate::AppWindow;
use crate::core::commands::lifecycle as core_lifecycle;
use crate::core::model::Bootstrap;
use crate::core::state::AppState;

use super::contexts::{
    self as contexts_ui, ContextsSnapshot, cleanup_summary, format_bytes, total_candidate_bytes,
};
use super::create::{CreatedWorkspace, create_adhoc_workspace, create_repo_workspace};
use super::lifecycle::{self, LifecycleSnapshot};
use super::notices::{NoticeEvent, NoticeState};
use super::profiles::{
    self as profiles_ui, ProfileForm, ProfileSaved, SubprofileForm, SubprofileSaved, profile_items,
    subprofile_items,
};
use super::repos::{add_repo, remove_repo, update_repo_profile};
use super::runtime::AppRuntime;
use super::session_files::{ExportOutcome, read_session_path, write_session_path};
use super::settings::{SettingsForm, load_settings, save_settings};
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
        sync_profile_form(window);
        sync_subprofile_form(window);
        if let Some(id) = selected_workspace_id(window) {
            bridge.load_log(id);
        }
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

    /// Arranca el workspace seleccionado y refresca lista, estado y log.
    pub fn start_workspace(&self, id: String) {
        if let Some(app) = self.window.upgrade() {
            mark_workspace_starting(&app, &id);
        }
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let id_for_async = id.clone();
        self.spawn(
            async move {
                let result = core_lifecycle::start_workspace(&state, id_for_async.clone()).await;
                let snapshot = lifecycle::refresh_snapshot(&state)?;
                let log = lifecycle::log_lines(&state, &id_for_async);
                Ok((result.map(|_| ()), snapshot, log))
            },
            move |app, (result, snapshot, log)| {
                apply_lifecycle_to_window(app, &snapshot, &notices);
                if selected_workspace_id(app).as_deref() == Some(id.as_str()) {
                    app.set_workspace_log(log.into());
                }
                if let Err(error) = result {
                    show_action_error(app, &notices, error);
                }
            },
        );
    }

    /// Para el workspace seleccionado y refresca lista, estado y log.
    pub fn stop_workspace(&self, id: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let id_for_async = id.clone();
        self.spawn(
            async move {
                let result = core_lifecycle::stop_workspace(&state, id_for_async.clone()).await;
                let snapshot = lifecycle::refresh_snapshot(&state)?;
                let log = lifecycle::log_lines(&state, &id_for_async);
                Ok((result, snapshot, log))
            },
            move |app, (result, snapshot, log)| {
                apply_lifecycle_to_window(app, &snapshot, &notices);
                if selected_workspace_id(app).as_deref() == Some(id.as_str()) {
                    app.set_workspace_log(log.into());
                }
                if let Err(error) = result {
                    show_action_error(app, &notices, error);
                }
            },
        );
    }

    /// Carga el log del workspace indicado si sigue seleccionado al terminar.
    pub fn load_log(&self, id: String) {
        let state = Arc::clone(&self.state);
        let id_for_async = id.clone();
        self.spawn(
            async move {
                let log = lifecycle::log_lines(&state, &id_for_async);
                Ok((id_for_async, log))
            },
            move |app, (id, log)| {
                if selected_workspace_id(app).as_deref() == Some(id.as_str()) {
                    app.set_workspace_log(log.into());
                }
            },
        );
    }

    /// Importa un fichero de sesión desde una ruta absoluta: pide ticket de
    /// lectura, lee el contenido y lo muestra en el panel. Los errores van al
    /// banner común.
    pub fn import_session_file(&self, path: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || read_session_path(&state, &path))
                    .await
                    .map_err(|err| format!("No se pudo importar el fichero de sesión: {err}"))?
            },
            |app, imported| {
                let result = format!("Fichero importado desde {}", imported.path);
                app.set_session_file_path(imported.path.into());
                app.set_session_file_contents(imported.contents.into());
                app.set_session_file_overwrite_pending(false);
                app.set_session_file_result(result.into());
            },
        );
    }

    /// Exporta el contenido del panel a una ruta absoluta. Con `overwrite`
    /// falso, si el fichero existe se muestra la confirmación sin modificarlo.
    pub fn export_session_file(
        &self,
        path: String,
        contents: String,
        format: String,
        overwrite: bool,
    ) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    write_session_path(&state, &path, &contents, overwrite, &format)
                })
                .await
                .map_err(|err| format!("No se pudo exportar el fichero de sesión: {err}"))?
            },
            |app, outcome| match outcome {
                ExportOutcome::Saved(path) => {
                    app.set_session_file_path(path.clone().into());
                    app.set_session_file_overwrite_pending(false);
                    app.set_session_file_result(format!("Fichero exportado en {path}").into());
                }
                ExportOutcome::Exists(path) => {
                    app.set_session_file_path(path.clone().into());
                    app.set_session_file_overwrite_pending(true);
                    app.set_session_file_result(format!("Ya existe un archivo en {path}").into());
                }
            },
        );
    }

    /// Carga contextos abiertos y candidatos sin uso, sin modificar nada.
    pub fn load_contexts(&self) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || contexts_ui::refresh_contexts(&state))
                    .await
                    .map_err(|err| format!("No se pudieron cargar los contextos: {err}"))?
            },
            |app, snapshot| apply_contexts_to_window(app, &snapshot),
        );
    }

    /// Borra los contextos candidatos indicados (la confirmación se pide en
    /// Slint), refresca listas y muestra el resumen de borrados/skips/errores.
    pub fn delete_contexts(&self, hashes: Vec<String>) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                let outcome = core_lifecycle::delete_contexts(&state, hashes).await?;
                let summary = cleanup_summary(&outcome);
                let state_for_contexts = Arc::clone(&state);
                let contexts = tokio::task::spawn_blocking(move || {
                    contexts_ui::refresh_contexts(&state_for_contexts)
                })
                .await
                .map_err(|err| format!("No se pudieron cargar los contextos: {err}"))??;
                let state_for_lifecycle = Arc::clone(&state);
                let snapshot = tokio::task::spawn_blocking(move || {
                    lifecycle::refresh_snapshot(&state_for_lifecycle)
                })
                .await
                .map_err(|err| format!("No se pudo refrescar el estado: {err}"))??;
                Ok((contexts, snapshot, summary))
            },
            move |app, (contexts, snapshot, summary)| {
                apply_lifecycle_to_window(app, &snapshot, &notices);
                apply_contexts_to_window(app, &contexts);
                app.set_contexts_result(summary.into());
                app.set_context_cleanup_confirm(false);
            },
        );
    }

    /// Carga los ajustes globales y rellena el formulario de la ventana.
    pub fn load_settings(&self) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || load_settings(&state))
                    .await
                    .map_err(|err| format!("No se pudieron cargar los ajustes: {err}"))
            },
            |app, form| apply_settings_form(app, &form),
        );
    }

    /// Valida y guarda los ajustes globales, refresca el estado y actualiza el
    /// formulario con los valores efectivos.
    pub fn save_settings(&self, worktrees_root: String, idle_minutes: String) {
        let form = SettingsForm {
            worktrees_root,
            idle_minutes,
        };
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || save_settings(&state, &form))
                    .await
                    .map_err(|err| format!("No se pudieron guardar los ajustes: {err}"))?
            },
            move |app, saved| {
                apply_settings_form(app, &saved.form);
                apply_bootstrap_to_window(app, &saved.bootstrap, &notices);
                app.set_settings_visible(false);
            },
        );
    }

    /// Crea o actualiza un perfil, refresca listas y rellena el formulario con
    /// el manifiesto guardado.
    pub fn save_profile(&self, form: ProfileForm) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || profiles_ui::save_profile(&state, &form))
                    .await
                    .map_err(|err| format!("No se pudo guardar el perfil: {err}"))?
            },
            move |app, saved| apply_saved_profile(app, &saved, &notices),
        );
    }

    /// Duplica el perfil indicado con los datos del formulario como destino.
    pub fn duplicate_profile(&self, source_id: String, form: ProfileForm) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    profiles_ui::duplicate_profile(&state, &source_id, &form)
                })
                .await
                .map_err(|err| format!("No se pudo duplicar el perfil: {err}"))?
            },
            move |app, saved| apply_saved_profile(app, &saved, &notices),
        );
    }

    /// Borra un perfil y refresca listas y selección.
    pub fn delete_profile(&self, id: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || profiles_ui::delete_profile(&state, &id))
                    .await
                    .map_err(|err| format!("No se pudo borrar el perfil: {err}"))?
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
                sync_profile_form(app);
            },
        );
    }

    /// Crea o actualiza un subperfil y refresca listas y formulario.
    pub fn save_subprofile(&self, form: SubprofileForm) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || profiles_ui::save_subprofile(&state, &form))
                    .await
                    .map_err(|err| format!("No se pudo guardar el subperfil: {err}"))?
            },
            move |app, saved| apply_saved_subprofile(app, &saved, &notices),
        );
    }

    /// Borra un subperfil y refresca listas y selección.
    pub fn delete_subprofile(&self, id: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || profiles_ui::delete_subprofile(&state, &id))
                    .await
                    .map_err(|err| format!("No se pudo borrar el subperfil: {err}"))?
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
                sync_subprofile_form(app);
            },
        );
    }

    /// Carga el AGENTS.md del ámbito indicado en el editor.
    pub fn load_agents(&self, scope: String, target: String, fallback: Option<String>) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    profiles_ui::load_agents(&state, &scope, &target, fallback.as_deref())
                })
                .await
                .map_err(|err| format!("No se pudo cargar AGENTS.md: {err}"))?
            },
            |app, content| app.set_agents_content(content.into()),
        );
    }

    /// Guarda el AGENTS.md del ámbito indicado.
    pub fn save_agents(
        &self,
        scope: String,
        target: String,
        fallback: Option<String>,
        content: String,
    ) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    profiles_ui::save_agents(&state, &scope, &target, fallback.as_deref(), content)
                })
                .await
                .map_err(|err| format!("No se pudo guardar AGENTS.md: {err}"))?
            },
            move |app, ()| {
                let mut state = lock_notices(&notices);
                state.apply(NoticeEvent::Dismiss);
                render_notice(app, &state);
            },
        );
    }

    /// Relanza el bootstrap y el estado de ciclo de vida en Tokio (fuera del
    /// hilo de Slint) y actualiza lista, estado, log y avisos.
    pub fn refresh(&self) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let selected = self
            .window
            .upgrade()
            .and_then(|app| selected_workspace_id(&app));
        let selected_for_async = selected.clone();
        self.spawn(
            async move {
                let snapshot = lifecycle::refresh_snapshot(&state)?;
                let log = selected_for_async.map(|id| {
                    let log = lifecycle::log_lines(&state, &id);
                    (id, log)
                });
                Ok((snapshot, log))
            },
            move |app, (snapshot, log)| {
                apply_lifecycle_to_window(app, &snapshot, &notices);
                if let Some((id, log)) = log
                    && selected_workspace_id(app).as_deref() == Some(id.as_str())
                {
                    app.set_workspace_log(log.into());
                }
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

fn apply_contexts_to_window(app: &AppWindow, snapshot: &ContextsSnapshot) {
    let runtime = snapshot.runtime_items();
    let candidates = snapshot.candidate_items();
    let has_candidates = !candidates.is_empty();
    let total = format!(
        "{} contexto(s) candidato(s) · {} liberables",
        snapshot.candidates.len(),
        format_bytes(total_candidate_bytes(&snapshot.candidates))
    );
    app.set_runtime_contexts(ModelRc::from(Rc::new(VecModel::from(runtime))));
    app.set_context_candidates(ModelRc::from(Rc::new(VecModel::from(candidates))));
    app.set_contexts_candidates_total(total.into());
    if !has_candidates {
        app.set_context_cleanup_confirm(false);
    }
}

fn apply_lifecycle_to_window(
    app: &AppWindow,
    snapshot: &LifecycleSnapshot,
    notices: &Mutex<NoticeState>,
) {
    let items = snapshot.workspace_items();
    let selected = resolve_selection(app.get_selected_index(), items.len());
    let repos = repo_items(&snapshot.bootstrap);
    let selected_repo = resolve_selection(app.get_selected_repo_index(), repos.len());
    apply_state_to_window(
        app,
        &snapshot.bootstrap,
        items,
        selected,
        repos,
        selected_repo,
        notices,
    );
}

/// Id del workspace seleccionado en la lista de Slint.
pub fn selected_workspace_id(app: &AppWindow) -> Option<String> {
    let index = app.get_selected_index();
    if index < 0 {
        return None;
    }
    app.get_workspaces()
        .row_data(index as usize)
        .map(|workspace| workspace.id.to_string())
        .filter(|id| !id.is_empty())
}

/// Marca el workspace como «arrancando» mientras la acción está en curso.
fn mark_workspace_starting(app: &AppWindow, id: &str) {
    let model = app.get_workspaces();
    let count = model.row_count();
    let mut items = Vec::with_capacity(count);
    let mut changed = false;
    for index in 0..count {
        let Some(mut item) = model.row_data(index) else {
            continue;
        };
        if item.id == id && item.state != "arrancando" {
            item.state = "arrancando".into();
            item.active = false;
            let detail = item.detail.to_string();
            let mut segments: Vec<String> = detail.split(" · ").map(str::to_string).collect();
            if let Some(last) = segments.last_mut() {
                *last = "arrancando".to_string();
            }
            item.detail = segments.join(" · ").into();
            changed = true;
        }
        items.push(item);
    }
    if changed {
        app.set_workspaces(ModelRc::from(Rc::new(VecModel::from(items))));
    }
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

    let profiles = profile_items(&bootstrap.profiles);
    let selected_profile = resolve_selection(app.get_selected_profile_index(), profiles.len());
    app.set_profiles(ModelRc::from(Rc::new(VecModel::from(profiles))));
    app.set_selected_profile_index(selected_profile);

    let subprofiles = subprofile_items(&bootstrap.subprofiles);
    let selected_subprofile =
        resolve_selection(app.get_selected_subprofile_index(), subprofiles.len());
    app.set_subprofiles(ModelRc::from(Rc::new(VecModel::from(subprofiles))));
    app.set_selected_subprofile_index(selected_subprofile);

    let mut state = lock_notices(notices);
    state.apply(NoticeEvent::Bootstrap {
        error: bootstrap.error.clone(),
        notices: bootstrap.notices.clone(),
    });
    render_notice(app, &state);
}

fn apply_settings_form(app: &AppWindow, form: &SettingsForm) {
    app.set_settings_worktrees_root(form.worktrees_root.clone().into());
    app.set_settings_idle_minutes(form.idle_minutes.clone().into());
}

pub fn apply_profile_form(app: &AppWindow, form: &ProfileForm) {
    app.set_profile_id(form.id.clone().into());
    app.set_profile_name(form.name.clone().into());
    app.set_profile_description(form.description.clone().into());
    app.set_profile_model(form.model.clone().into());
    app.set_profile_models(form.models.clone().into());
}

pub fn apply_subprofile_form(app: &AppWindow, form: &SubprofileForm) {
    app.set_subprofile_id(form.id.clone().into());
    app.set_subprofile_name(form.name.clone().into());
    app.set_subprofile_repo(form.repo_id.clone().into());
    app.set_subprofile_instructions(form.instructions.clone().into());
}

fn apply_saved_profile(app: &AppWindow, saved: &ProfileSaved, notices: &Mutex<NoticeState>) {
    apply_bootstrap_to_window(app, &saved.bootstrap, notices);
    if let Some(index) = saved
        .bootstrap
        .profiles
        .iter()
        .position(|profile| profile.id == saved.manifest.id)
    {
        app.set_selected_profile_index(index as i32);
    }
    apply_profile_form(app, &ProfileForm::from_manifest(&saved.manifest));
}

fn apply_saved_subprofile(app: &AppWindow, saved: &SubprofileSaved, notices: &Mutex<NoticeState>) {
    apply_bootstrap_to_window(app, &saved.bootstrap, notices);
    if let Some(index) = saved
        .bootstrap
        .subprofiles
        .iter()
        .position(|subprofile| subprofile.id == saved.subprofile.id)
    {
        app.set_selected_subprofile_index(index as i32);
    }
    apply_subprofile_form(app, &SubprofileForm::from_subprofile(&saved.subprofile));
}

fn sync_profile_form(app: &AppWindow) {
    let index = app.get_selected_profile_index();
    let form = if index >= 0 {
        app.get_profiles()
            .row_data(index as usize)
            .map(|item| ProfileForm {
                id: item.id.to_string(),
                name: item.name.to_string(),
                description: item.description.to_string(),
                model: item.model.to_string(),
                models: item.models.to_string(),
            })
            .unwrap_or_default()
    } else {
        ProfileForm::default()
    };
    apply_profile_form(app, &form);
}

fn sync_subprofile_form(app: &AppWindow) {
    let index = app.get_selected_subprofile_index();
    let form = if index >= 0 {
        app.get_subprofiles()
            .row_data(index as usize)
            .map(|item| SubprofileForm {
                id: item.id.to_string(),
                name: item.name.to_string(),
                repo_id: item.repo.to_string(),
                instructions: item.instructions.to_string(),
            })
            .unwrap_or_default()
    } else {
        SubprofileForm::default()
    };
    apply_subprofile_form(app, &form);
}

fn show_action_error(app: &AppWindow, notices: &Mutex<NoticeState>, message: String) {
    let mut state = lock_notices(notices);
    state.apply(NoticeEvent::ActionFailed(message));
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
