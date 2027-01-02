//! Puente entre la UI Slint y las acciones asíncronas del núcleo.
//!
//! Las acciones corren en el runtime Tokio de `AppRuntime`. El resultado se
//! entrega al hilo de UI con `slint::invoke_from_event_loop` (el canal del
//! bucle de eventos de Slint) y un `Weak<AppWindow>`: si la ventana ya se cerró
//! el resultado se descarta y nunca se tocan propiedades desde otro hilo.

use std::future::Future;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use slint::{ComponentHandle, Model as _, ModelRc, VecModel, Weak};

use crate::core::commands::common::now_ms;
use crate::core::commands::lifecycle as core_lifecycle;
use crate::core::commands::preview as preview_cmd;
use crate::core::commands::workspaces as workspace_cmd;
use crate::core::domain::chat::{
    ChatStreamAction, DEFAULT_GOAL_TURNS, Goal, apply_chat_event, chat_stream_reducer,
    event_requests_reload, event_touches_session_list, initial_chat_stream_state, serialize_goal,
};
use crate::core::model::{Bootstrap, WorkspaceMode};
use crate::core::state::AppState;
use crate::core::terminal::{PtyEvent, PtySession};
use crate::core::updater;
use crate::{
    AppWindow, ChatBlockItem, ShortcutItem, TerminalLineItem, TerminalSpanItem, ToastItem,
};

use super::appearance::apply_appearance;
use super::changes::{self as changes_ui, ChangesSnapshot, CommitOutcome, DiffView};
use super::chat::{self as chat_ui, ChatBlockData, ChatSnapshot};
use super::contexts::{
    self as contexts_ui, ContextsSnapshot, cleanup_summary, format_bytes, total_candidate_bytes,
};
use super::create::{CreatedWorkspace, create_adhoc_workspace, create_repo_workspace};
use super::coordinator as coordinator_ui;
use super::delegations::{self as delegations_ui, DelegationForm, DelegationSnapshot};
use super::features::{
    self as features_ui, FeatureForm, FeatureSnapshot,
};
use super::lifecycle::{self, LifecycleSnapshot};
use super::notices::{NoticeEvent, NoticeState};
use super::notifications::{NotificationQueue, ToastKind, send_native};
use super::overlays::{self, OverlayContext, apply_overlay_spec};
use super::preview as preview_ui;
use super::profiles::{
    self as profiles_ui, ProfileForm, ProfileSaved, SubprofileForm, SubprofileSaved, profile_items,
    subprofile_items,
};
use super::race::{self as race_ui, RaceForm, RaceSnapshot};
use super::repos::{add_repo, remove_repo, update_repo_profile};
use super::runtime::AppRuntime;
use super::session_files::{
    ExportOutcome, ImportedSession, SessionDialogOutcome, SessionPathChoice, pick_export_dialog,
    pick_export_dialog_named, pick_import_dialog, read_session_path, resolve_path_choice,
    write_session_path,
};
use super::settings::{SettingsForm, load_settings, save_settings};
use super::terminal as terminal_ui;
use super::view::{repo_items, resolve_selection, workspace_items};

struct ChatStreamHandle {
    id: u64,
    workspace_id: String,
    session_id: String,
    cancel: tokio::sync::watch::Sender<bool>,
}

enum DeleteWorkspaceOutcome {
    Deleted(Box<LifecycleSnapshot>),
    Dirty { name: String, branch: String },
}

enum ChatExportOutcome {
    Cancelled,
    Written(ExportOutcome, String, String),
    Manual { contents: String, format: String },
}

static NEXT_CHAT_STREAM_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct UiBridge {
    handle: tokio::runtime::Handle,
    state: Arc<AppState>,
    window: Weak<AppWindow>,
    notices: Arc<Mutex<NoticeState>>,
    toasts: Arc<Mutex<NotificationQueue>>,
    chat_stream: Arc<Mutex<Option<ChatStreamHandle>>>,
    terminals: Arc<Mutex<terminal_ui::TerminalManager>>,
    preview_probe_generation: Arc<AtomicU64>,
    pending_update: Arc<Mutex<Option<updater::UpdateInfo>>>,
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
            toasts: Arc::new(Mutex::new(NotificationQueue::default())),
            chat_stream: Arc::new(Mutex::new(None)),
            terminals: Arc::new(Mutex::new(terminal_ui::TerminalManager::new())),
            preview_probe_generation: Arc::new(AtomicU64::new(0)),
            pending_update: Arc::new(Mutex::new(None)),
        };
        bridge.apply_bootstrap(runtime.bootstrap());
        sync_profile_form(window);
        sync_subprofile_form(window);
        bridge.refresh_features();
        if let Some(id) = selected_workspace_id(window) {
            let active = window
                .get_workspaces()
                .row_data(window.get_selected_index().max(0) as usize)
                .is_some_and(|item| item.active);
            bridge.load_log(id.clone());
            if active && window.get_active_tab() == "chat" {
                bridge.load_chat(id, None);
            }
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

    /// Descarta un toast in-app por su id. Solo para el hilo de UI.
    pub fn dismiss_toast(&self, id: i32) {
        let Some(app) = self.window.upgrade() else {
            return;
        };
        if id <= 0 {
            return;
        }
        let mut queue = lock_toasts(&self.toasts);
        queue.dismiss(id as u64);
        render_toasts(&app, &queue);
    }

    /// Crea un workspace adhoc en Tokio (fuera del hilo de Slint), refresca la
    /// lista desde el bootstrap y selecciona el nuevo.
    pub fn create_workspace(&self, name: String, folder: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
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
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Workspace",
                    "Workspace creado correctamente.",
                );
            },
        );
    }

    /// Crea un workspace principal o worktree a partir de un repositorio.
    pub fn create_repo_workspace(&self, name: String, repo_id: String, mode: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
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
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Workspace",
                    "Workspace creado correctamente.",
                );
            },
        );
    }

    /// Añade un repositorio por ruta y refresca listas y avisos.
    pub fn add_repo(&self, path: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || add_repo(&state, &path))
                    .await
                    .map_err(|err| format!("No se pudo añadir el repositorio: {err}"))?
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
                app.set_repo_path("".into());
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Repositorio",
                    "Repositorio añadido.",
                );
            },
        );
    }

    /// Quita un repositorio y refresca listas y avisos.
    pub fn remove_repo(&self, id: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || remove_repo(&state, &id))
                    .await
                    .map_err(|err| format!("No se pudo quitar el repositorio: {err}"))?
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Repositorio",
                    "Repositorio quitado.",
                );
            },
        );
    }

    /// Asigna o quita el perfil de un repositorio y refresca listas y avisos.
    pub fn update_repo_profile(&self, id: String, profile_id: Option<String>) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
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
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Repositorio",
                    "Perfil del repositorio actualizado.",
                );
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
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        let id_for_async = id.clone();
        let id_for_chat = id.clone();
        let bridge_for_cb = self.clone();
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
                match result {
                    Ok(()) => {
                        push_toast(
                            app,
                            &toasts,
                            state_notifications_enabled(&notify_state),
                            ToastKind::Success,
                            "Workspace",
                            "Workspace arrancado.",
                        );
                        if selected_workspace_id(app).as_deref() == Some(id_for_chat.as_str())
                            && app.get_active_tab() == "chat"
                        {
                            bridge_for_cb.load_chat(id_for_chat, None);
                        }
                    }
                    Err(error) => show_action_error(app, &notices, &toasts, &notify_state, error),
                }
            },
        );
    }

    /// Para el workspace seleccionado y refresca lista, estado y log.
    pub fn stop_workspace(&self, id: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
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
                match result {
                    Ok(_) => push_toast(
                        app,
                        &toasts,
                        state_notifications_enabled(&notify_state),
                        ToastKind::Success,
                        "Workspace",
                        "Workspace parado.",
                    ),
                    Err(error) => show_action_error(app, &notices, &toasts, &notify_state, error),
                }
            },
        );
    }

    /// Borra un workspace tras la confirmación de la UI. Si es un worktree
    /// sucio y no se pidió `force`, devuelve un resultado que abre la segunda
    /// confirmación con `DELETE_WORKSPACE_FORCE`.
    pub fn delete_workspace(&self, id: String, force: bool) {
        self.stop_chat_stream();
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        let id_for_async = id.clone();
        self.spawn(
            async move {
                struct Probe {
                    is_worktree: bool,
                    dirty: bool,
                    name: String,
                    branch: String,
                }
                let probe_state = Arc::clone(&state);
                let probe_id = id_for_async.clone();
                let probe = tokio::task::spawn_blocking(move || -> Result<Probe, String> {
                    let workspace = probe_state
                        .workspaces
                        .lock()
                        .map_err(|_| "estado bloqueado".to_string())?
                        .iter()
                        .find(|workspace| workspace.id == probe_id)
                        .cloned()
                        .ok_or_else(|| format!("Workspace '{probe_id}' no existe"))?;
                    let is_worktree = workspace.mode == WorkspaceMode::Worktree;
                    let mut dirty = false;
                    if is_worktree && !force {
                        dirty =
                            core_lifecycle::worktree_status(&probe_state, probe_id.clone())?.dirty;
                    }
                    Ok(Probe {
                        is_worktree,
                        dirty,
                        name: workspace.name,
                        branch: workspace.branch.unwrap_or_default(),
                    })
                })
                .await
                .map_err(|err| format!("No se pudo preparar el borrado: {err}"))??;
                if probe.dirty && !force {
                    return Ok(DeleteWorkspaceOutcome::Dirty {
                        name: probe.name,
                        branch: probe.branch,
                    });
                }
                workspace_cmd::delete_workspace(
                    &state,
                    id_for_async,
                    Some(probe.is_worktree),
                    Some(force),
                    Some(false),
                )
                .await?;
                let snapshot = lifecycle::refresh_snapshot(&state)?;
                Ok(DeleteWorkspaceOutcome::Deleted(Box::new(snapshot)))
            },
            move |app, outcome| match outcome {
                DeleteWorkspaceOutcome::Deleted(snapshot) => {
                    apply_lifecycle_to_window(app, &snapshot, &notices);
                    app.set_workspace_log("".into());
                    push_toast(
                        app,
                        &toasts,
                        state_notifications_enabled(&notify_state),
                        ToastKind::Success,
                        "Workspace",
                        "Workspace eliminado.",
                    );
                }
                DeleteWorkspaceOutcome::Dirty { name, branch } => {
                    let context = OverlayContext {
                        name,
                        branch,
                        worktree: true,
                        ..OverlayContext::default()
                    };
                    if let Some(spec) =
                        overlays::overlay_for(overlays::DELETE_WORKSPACE_FORCE, &context)
                    {
                        apply_overlay_spec(app, &spec);
                    }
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
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || read_session_path(&state, &path))
                    .await
                    .map_err(|err| format!("No se pudo importar el fichero de sesión: {err}"))?
            },
            move |app, imported| {
                apply_imported_session(app, &toasts, &notify_state, imported);
            },
        );
    }

    /// Abre el diálogo nativo para elegir un `.json`, pide el ticket con
    /// `begin_session_file` y lo importa. Si el diálogo no está disponible se
    /// usa `fallback` (la ruta absoluta escrita a mano).
    pub fn prompt_import_session_file(&self, fallback: String) {
        let state = Arc::clone(&self.state);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                let outcome = tokio::task::spawn_blocking(pick_import_dialog)
                    .await
                    .map_err(|err| format!("No se pudo abrir el diálogo de archivo: {err}"))?;
                match resolve_path_choice(outcome, &fallback) {
                    SessionPathChoice::Cancelled => Ok(None),
                    SessionPathChoice::NeedsManualPath => Err(
                        "No hay diálogo de archivos disponible: escribe una ruta absoluta .json en el campo"
                            .to_string(),
                    ),
                    SessionPathChoice::Use(path) => {
                        let state = Arc::clone(&state);
                        let imported = tokio::task::spawn_blocking(move || {
                            read_session_path(&state, &path)
                        })
                        .await
                        .map_err(|err| format!("No se pudo importar el fichero de sesión: {err}"))??;
                        Ok(Some(imported))
                    }
                }
            },
            move |app, imported| {
                if let Some(imported) = imported {
                    apply_imported_session(app, &toasts, &notify_state, imported);
                }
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
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    write_session_path(&state, &path, &contents, overwrite, &format)
                })
                .await
                .map_err(|err| format!("No se pudo exportar el fichero de sesión: {err}"))?
            },
            move |app, outcome| {
                apply_export_outcome(app, &toasts, &notify_state, outcome);
            },
        );
    }

    /// Abre el diálogo nativo de guardado (`.json` o `.md` según `format`),
    /// pide el ticket y exporta. Si el diálogo no está disponible usa
    /// `fallback` como ruta absoluta manual.
    pub fn prompt_export_session_file(&self, fallback: String, contents: String, format: String) {
        let state = Arc::clone(&self.state);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                let dialog_format = format.clone();
                let outcome = tokio::task::spawn_blocking(move || {
                    pick_export_dialog(&dialog_format)
                })
                .await
                .map_err(|err| format!("No se pudo abrir el diálogo de archivo: {err}"))?;
                match resolve_path_choice(outcome, &fallback) {
                    SessionPathChoice::Cancelled => Ok(None),
                    SessionPathChoice::NeedsManualPath => Err(
                        "No hay diálogo de archivos disponible: escribe una ruta absoluta .json o .md en el campo"
                            .to_string(),
                    ),
                    SessionPathChoice::Use(path) => {
                        let state = Arc::clone(&state);
                        let outcome = tokio::task::spawn_blocking(move || {
                            write_session_path(&state, &path, &contents, false, &format)
                        })
                        .await
                        .map_err(|err| {
                            format!("No se pudo exportar el fichero de sesión: {err}")
                        })??;
                        Ok(Some(outcome))
                    }
                }
            },
            move |app, outcome| {
                if let Some(outcome) = outcome {
                    apply_export_outcome(app, &toasts, &notify_state, outcome);
                }
            },
        );
    }

    /// Exporta la sesión activa (JSON o Markdown) usando el diálogo nativo y
    /// los tickets de un solo uso de `session_files`.
    pub fn export_chat_session(
        &self,
        workspace_id: String,
        session_id: String,
        title: String,
        format: String,
    ) {
        let state = Arc::clone(&self.state);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                let transfer =
                    chat_ui::export_chat_session(&state, &workspace_id, &session_id).await?;
                let prepared =
                    chat_ui::prepare_session_export(&transfer, &format, &title, now_ms() as i64)?;
                let dialog_format = prepared.format.to_string();
                let default_name = prepared.suggested_name;
                let dialog = tokio::task::spawn_blocking(move || {
                    pick_export_dialog_named(&dialog_format, &default_name)
                })
                .await
                .map_err(|err| format!("No se pudo abrir el diálogo de archivo: {err}"))?;
                match dialog {
                    SessionDialogOutcome::Cancelled => Ok(ChatExportOutcome::Cancelled),
                    SessionDialogOutcome::Unavailable => Ok(ChatExportOutcome::Manual {
                        contents: prepared.contents,
                        format: prepared.format.to_string(),
                    }),
                    SessionDialogOutcome::Picked(path) => {
                        let write_state = Arc::clone(&state);
                        let write_format = prepared.format.to_string();
                        let contents = prepared.contents.clone();
                        let outcome = tokio::task::spawn_blocking(move || {
                            write_session_path(
                                &write_state,
                                &path,
                                &contents,
                                false,
                                &write_format,
                            )
                        })
                        .await
                        .map_err(|err| {
                            format!("No se pudo exportar el fichero de sesión: {err}")
                        })??;
                        Ok(ChatExportOutcome::Written(
                            outcome,
                            prepared.contents,
                            prepared.format.to_string(),
                        ))
                    }
                }
            },
            move |app, outcome| match outcome {
                ChatExportOutcome::Cancelled => {}
                ChatExportOutcome::Written(outcome, contents, format) => {
                    if matches!(outcome, ExportOutcome::Exists(_)) {
                        match &outcome {
                            ExportOutcome::Exists(path) => {
                                app.set_session_file_path(path.as_str().into());
                            }
                            ExportOutcome::Saved(path) => {
                                app.set_session_file_path(path.as_str().into());
                            }
                        }
                        app.set_session_file_contents(contents.into());
                        app.set_session_file_format(format.into());
                        app.set_session_file_overwrite_pending(true);
                    }
                    apply_export_outcome(app, &toasts, &notify_state, outcome);
                }
                ChatExportOutcome::Manual { contents, format } => {
                    let message = "No hay diálogo de archivos disponible: escribe una ruta absoluta y pulsa Exportar archivo…".to_string();
                    app.set_settings_visible(false);
                    app.set_active_tab("chat".into());
                    app.set_dock_tab("archivos".into());
                    app.set_dock_open(true);
                    app.set_session_file_contents(contents.into());
                    app.set_session_file_format(format.into());
                    app.set_session_file_result(message.clone().into());
                    push_toast(
                        app,
                        &toasts,
                        state_notifications_enabled(&notify_state),
                        ToastKind::Info,
                        "Archivo de sesión",
                        &message,
                    );
                }
            },
        );
    }

    /// Carga estado git, diff y estado de gh del workspace seleccionado.
    pub fn load_changes(&self, workspace_id: String, diff_staged: bool) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let snapshot = changes_ui::refresh_changes(&state, &workspace_id)?;
                    let diff = changes_ui::diff_snapshot(&state, &workspace_id, diff_staged)?;
                    let gh = changes_ui::gh_status();
                    Ok((workspace_id, snapshot, diff, gh))
                })
                .await
                .map_err(|err| format!("No se pudo cargar el estado de git: {err}"))?
            },
            move |app, (id, snapshot, diff, gh)| {
                if selected_workspace_id(app).as_deref() != Some(id.as_str()) {
                    return;
                }
                apply_changes_snapshot(app, &snapshot);
                apply_diff(app, &diff);
                app.set_gh_status_text(changes_ui::gh_status_text(&gh).into());
                app.set_changes_commit_confirm(false);
                app.set_changes_commit_warning("".into());
                app.set_changes_result("".into());
                app.set_gh_pr_result("".into());
            },
        );
    }

    /// Refresca el panel de cambios manteniendo el modo de diff visible.
    pub fn refresh_changes(&self, workspace_id: String, diff_staged: bool) {
        self.load_changes(workspace_id, diff_staged);
    }

    /// Prepara ficheros concretos y refresca estado y diff.
    pub fn stage_changes(&self, workspace_id: String, paths: Vec<String>, diff_staged: bool) {
        self.update_index(workspace_id, paths, diff_staged, true);
    }

    /// Quita ficheros del índice y refresca estado y diff.
    pub fn unstage_changes(&self, workspace_id: String, paths: Vec<String>, diff_staged: bool) {
        self.update_index(workspace_id, paths, diff_staged, false);
    }

    fn update_index(
        &self,
        workspace_id: String,
        paths: Vec<String>,
        diff_staged: bool,
        stage: bool,
    ) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let snapshot = if stage {
                        changes_ui::stage(&state, &workspace_id, &paths)?
                    } else {
                        changes_ui::unstage(&state, &workspace_id, &paths)?
                    };
                    let diff = changes_ui::diff_snapshot(&state, &workspace_id, diff_staged)?;
                    Ok((workspace_id, snapshot, diff))
                })
                .await
                .map_err(|err| format!("No se pudo actualizar el índice de git: {err}"))?
            },
            move |app, (id, snapshot, diff)| {
                if selected_workspace_id(app).as_deref() != Some(id.as_str()) {
                    return;
                }
                apply_changes_snapshot(app, &snapshot);
                apply_diff(app, &diff);
                app.set_changes_commit_confirm(false);
                app.set_changes_commit_warning("".into());
                app.set_changes_result("".into());
            },
        );
    }

    /// Carga el diff unificado del índice o del árbol de trabajo.
    pub fn load_diff(&self, workspace_id: String, staged: bool) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let diff = changes_ui::diff_snapshot(&state, &workspace_id, staged)?;
                    Ok((workspace_id, diff))
                })
                .await
                .map_err(|err| format!("No se pudo cargar el diff: {err}"))?
            },
            move |app, (id, diff)| {
                if selected_workspace_id(app).as_deref() == Some(id.as_str()) {
                    apply_diff(app, &diff);
                }
            },
        );
    }

    /// Hace commit si el dominio lo permite; si hay cambios sin preparar pide
    /// confirmación explícita en el panel.
    pub fn commit_changes(
        &self,
        workspace_id: String,
        message: String,
        confirmed_unstaged: bool,
        diff_staged: bool,
    ) {
        let state = Arc::clone(&self.state);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let outcome =
                        changes_ui::commit(&state, &workspace_id, &message, confirmed_unstaged)?;
                    match outcome {
                        CommitOutcome::NeedsConfirmation { message, unstaged } => {
                            Ok((workspace_id, None, Some((message, unstaged))))
                        }
                        CommitOutcome::Committed { oid, snapshot } => {
                            let diff =
                                changes_ui::diff_snapshot(&state, &workspace_id, diff_staged)?;
                            Ok((workspace_id, Some((oid, message, snapshot, diff)), None))
                        }
                    }
                })
                .await
                .map_err(|err| format!("No se pudo crear el commit: {err}"))?
            },
            move |app, (id, committed, confirmation)| {
                if selected_workspace_id(app).as_deref() != Some(id.as_str()) {
                    return;
                }
                if let Some((message, unstaged)) = confirmation {
                    app.set_changes_commit_confirm(true);
                    app.set_changes_commit_warning(
                        changes_ui::commit_confirmation_text(&message, &unstaged).into(),
                    );
                    return;
                }
                if let Some((oid, message, snapshot, diff)) = committed {
                    apply_changes_snapshot(app, &snapshot);
                    apply_diff(app, &diff);
                    app.set_changes_commit_confirm(false);
                    app.set_changes_commit_warning("".into());
                    app.set_changes_commit_message("".into());
                    let short: String = oid.chars().take(7).collect();
                    let result = format!("Commit {short} creado: {}", message.trim());
                    app.set_changes_result(result.clone().into());
                    push_toast(
                        app,
                        &toasts,
                        state_notifications_enabled(&notify_state),
                        ToastKind::Success,
                        "Commit",
                        &result,
                    );
                }
            },
        );
    }

    /// Publica la rama actual con el destino calculado por el dominio.
    pub fn push_changes(&self, workspace_id: String, diff_staged: bool) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let outcome = changes_ui::push_changes(&state, &workspace_id)?;
                    let diff = changes_ui::diff_snapshot(&state, &workspace_id, diff_staged)?;
                    Ok((workspace_id, outcome, diff))
                })
                .await
                .map_err(|err| format!("No se pudo publicar la rama: {err}"))?
            },
            move |app, (id, outcome, diff)| {
                if selected_workspace_id(app).as_deref() != Some(id.as_str()) {
                    return;
                }
                apply_changes_snapshot(app, &outcome.snapshot);
                apply_diff(app, &diff);
                app.set_changes_result(outcome.message.into());
            },
        );
    }

    /// Fusiona los cambios de un worktree de origen en el workspace actual.
    pub fn merge_worktree(
        &self,
        workspace_id: String,
        source: String,
        base: String,
        diff_staged: bool,
    ) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let outcome =
                        changes_ui::merge_worktree(&state, &workspace_id, &source, &base)?;
                    let diff = changes_ui::diff_snapshot(&state, &workspace_id, diff_staged)?;
                    Ok((workspace_id, outcome, diff))
                })
                .await
                .map_err(|err| format!("No se pudo fusionar el worktree: {err}"))?
            },
            move |app, (id, outcome, diff)| {
                if selected_workspace_id(app).as_deref() != Some(id.as_str()) {
                    return;
                }
                apply_changes_snapshot(app, &outcome.snapshot);
                apply_diff(app, &diff);
                app.set_changes_result(outcome.message.into());
            },
        );
    }

    /// Rellena el formulario de PR con el borrador de los commits de la rama.
    pub fn draft_pr(&self, workspace_id: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let draft = changes_ui::draft_pr(&state, &workspace_id)?;
                    Ok((workspace_id, draft))
                })
                .await
                .map_err(|err| format!("No se pudo generar el borrador de PR: {err}"))?
            },
            move |app, (id, draft)| {
                if selected_workspace_id(app).as_deref() != Some(id.as_str()) {
                    return;
                }
                app.set_gh_pr_base(draft.base.into());
                app.set_gh_pr_head(draft.head.into());
                app.set_gh_pr_title(draft.title.into());
                app.set_gh_pr_body(draft.body.into());
                app.set_gh_pr_result(
                    "Borrador generado desde los commits de la rama.".into(),
                );
            },
        );
    }

    /// Comprueba instalación y sesión de `gh`, sin fallar la UI si falta.
    pub fn load_gh_status(&self) {
        self.spawn(
            async move {
                tokio::task::spawn_blocking(changes_ui::gh_status)
                    .await
                    .map_err(|err| format!("No se pudo comprobar gh: {err}"))
            },
            |app, status| {
                app.set_gh_status_text(changes_ui::gh_status_text(&status).into());
            },
        );
    }

    /// Consulta la PR de la rama actual del workspace.
    pub fn load_pr(&self, workspace_id: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let pr = changes_ui::pr_view(&state, &workspace_id)?;
                    Ok((workspace_id, pr))
                })
                .await
                .map_err(|err| format!("No se pudo consultar la pull request: {err}"))?
            },
            move |app, (id, pr)| {
                if selected_workspace_id(app).as_deref() == Some(id.as_str()) {
                    app.set_gh_pr_text(changes_ui::pr_text(pr.as_ref()).into());
                }
            },
        );
    }

    /// Consulta los checks de la PR de la rama actual.
    pub fn load_pr_checks(&self, workspace_id: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let checks = changes_ui::pr_checks(&state, &workspace_id)?;
                    Ok((workspace_id, checks))
                })
                .await
                .map_err(|err| format!("No se pudieron consultar los checks: {err}"))?
            },
            move |app, (id, checks)| {
                if selected_workspace_id(app).as_deref() != Some(id.as_str()) {
                    return;
                }
                let summary = changes_ui::checks_summary_text(&checks);
                let items: Vec<crate::PullRequestCheckItem> =
                    checks.iter().map(changes_ui::check_item).collect();
                app.set_pr_checks(ModelRc::from(Rc::new(VecModel::from(items))));
                app.set_gh_checks_summary(summary.into());
            },
        );
    }

    /// Crea una PR con los datos del formulario y muestra su enlace.
    pub fn create_pr(
        &self,
        workspace_id: String,
        base: String,
        head: String,
        title: String,
        body: String,
    ) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let url = changes_ui::create_pr(
                        &state,
                        &workspace_id,
                        &base,
                        &head,
                        &title,
                        &body,
                    )?;
                    let pr = changes_ui::pr_view(&state, &workspace_id).ok().flatten();
                    Ok((workspace_id, url, pr))
                })
                .await
                .map_err(|err| format!("No se pudo crear la pull request: {err}"))?
            },
            move |app, (id, url, pr)| {
                if selected_workspace_id(app).as_deref() != Some(id.as_str()) {
                    return;
                }
                app.set_gh_pr_result(format!("PR creada: {url}").into());
                if let Some(pr) = pr {
                    app.set_gh_pr_text(changes_ui::pr_text(Some(&pr)).into());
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
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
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
                app.set_contexts_result(summary.clone().into());
                app.set_context_cleanup_confirm(false);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Contextos",
                    &summary,
                );
            },
        );
    }

    /// Lista features y carga el detalle de la seleccionada.
    pub fn refresh_features(&self) {
        let state = Arc::clone(&self.state);
        let selected = self
            .window
            .upgrade()
            .and_then(|app| selected_feature_id(&app));
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    features_ui::refresh(&state, selected.as_deref())
                })
                .await
                .map_err(|err| format!("No se pudieron cargar las features: {err}"))?
            },
            |app, snapshot| apply_features_snapshot(app, &snapshot),
        );
    }

    /// Selecciona una feature y carga su detalle, pasos y artefactos.
    pub fn select_feature(&self, id: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || features_ui::refresh(&state, Some(&id)))
                    .await
                    .map_err(|err| format!("No se pudo cargar la feature: {err}"))?
            },
            |app, snapshot| apply_features_snapshot(app, &snapshot),
        );
    }

    /// Crea o actualiza una feature desde el editor.
    pub fn save_feature(&self, form: FeatureForm) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    features_ui::save_feature_form(&state, &form)
                })
                .await
                .map_err(|err| format!("No se pudo guardar la feature: {err}"))?
            },
            |app, saved| {
                apply_features_snapshot(app, &saved.snapshot);
                set_feature_result(app, saved.summary, false);
            },
        );
    }

    /// Guarda las instrucciones del runner de la feature seleccionada.
    pub fn save_feature_instructions(&self, id: String, content: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    features_ui::save_instructions(&state, &id, content)
                })
                .await
                .map_err(|err| format!("No se pudieron guardar las instrucciones: {err}"))?
            },
            |app, saved| {
                apply_features_snapshot(app, &saved.snapshot);
                set_feature_result(app, saved.summary, false);
            },
        );
    }

    /// Escribe un artefacto de la feature y refresca la lista y el detalle.
    pub fn write_feature_artifact(&self, id: String, name: String, content: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    features_ui::write_artifact(&state, &id, &name, &content)
                })
                .await
                .map_err(|err| format!("No se pudo guardar el artefacto: {err}"))?
            },
            |app, saved| {
                apply_features_snapshot(app, &saved.snapshot);
                set_feature_result(app, saved.summary, false);
            },
        );
    }

    /// Confirma la feature y expande sus pasos con el dominio.
    pub fn confirm_feature(&self, id: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    features_ui::confirm_and_start(&state, &id)
                })
                .await
                .map_err(|err| format!("No se pudo preparar la feature: {err}"))?
            },
            |app, saved| {
                apply_features_snapshot(app, &saved.snapshot);
                set_feature_result(app, saved.summary, false);
            },
        );
    }

    /// Avanza un paso: finalizar (`finish`) o aprobar (`approve`).
    pub fn advance_feature_step(&self, id: String, step_id: String, action: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    features_ui::advance_step(&state, &id, &step_id, &action)
                })
                .await
                .map_err(|err| format!("No se pudo actualizar el paso: {err}"))?
            },
            |app, saved| {
                apply_features_snapshot(app, &saved.snapshot);
                set_feature_result(app, saved.summary, false);
            },
        );
    }

    /// Provisiona los worktrees de la feature seleccionada.
    pub fn provision_feature(&self, id: String) {
        let state = Arc::clone(&self.state);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || features_ui::provision(&state, &id))
                    .await
                    .map_err(|err| format!("No se pudo provisionar la feature: {err}"))?
            },
            move |app, result| {
                apply_features_snapshot(app, &result.snapshot);
                let kind = if result.blocked {
                    ToastKind::Error
                } else {
                    ToastKind::Success
                };
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    kind,
                    "Feature",
                    &result.summary,
                );
                set_feature_result(app, result.summary, result.blocked);
            },
        );
    }

    /// Previsualiza el borrado sin tocar disco.
    pub fn preview_feature_delete(&self, id: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || features_ui::delete_preview(&state, &id))
                    .await
                    .map_err(|err| format!("No se pudo preparar el borrado: {err}"))?
            },
            |app, view| {
                let entries = view.entries.clone();
                app.set_feature_delete_entries(ModelRc::from(Rc::new(VecModel::from(entries))));
                app.set_feature_delete_warning(view.warning.into());
                app.set_feature_delete_dirty_required(view.dirty_required);
                app.set_feature_force_dirty(false);
                app.set_feature_delete_preview_visible(true);
                app.set_feature_result("".into());
                app.set_feature_result_is_error(false);
            },
        );
    }

    /// Borra la feature tras la confirmación (con `force_dirty` si procede).
    pub fn delete_feature(&self, id: String, force_dirty: bool) {
        let state = Arc::clone(&self.state);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move { features_ui::delete_feature(&state, &id, force_dirty).await },
            move |app, result| {
                apply_features_snapshot(app, &result.snapshot);
                app.set_feature_delete_preview_visible(false);
                app.set_feature_force_dirty(false);
                app.set_feature_delete_warning("".into());
                app.set_feature_delete_entries(ModelRc::from(Rc::new(VecModel::from(
                    Vec::<crate::FeatureDeleteEntryItem>::new(),
                ))));
                let kind = if result.deleted {
                    ToastKind::Success
                } else {
                    ToastKind::Error
                };
                set_feature_result(app, result.message.clone(), !result.deleted);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    kind,
                    "Feature",
                    &result.message,
                );
            },
        );
    }

    /// Para el turno en curso en el servidor y pausa su objetivo activo.
    pub fn stop_chat_turn(&self, workspace_id: String, session_id: String) {
        let state = Arc::clone(&self.state);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        let ws_for_ui = workspace_id.clone();
        let session_for_ui = session_id.clone();
        self.spawn(
            async move {
                chat_ui::interrupt_chat_session(&state, &workspace_id, &session_id).await?;
                let pause_state = Arc::clone(&state);
                let ws = workspace_id.clone();
                let session = session_id.clone();
                tokio::task::spawn_blocking(move || {
                    chat_ui::pause_session_goal(&pause_state, &ws, &session, now_ms() as i64)
                })
                .await
                .map_err(|err| format!("No se pudo pausar el objetivo: {err}"))?
            },
            move |app, paused| {
                if selected_workspace_id(app).as_deref() == Some(ws_for_ui.as_str())
                    && app.get_chat_selected_session().as_str() == session_for_ui.as_str()
                {
                    app.set_chat_busy(false);
                    app.set_chat_stream_blocks(ModelRc::from(Rc::new(VecModel::from(
                        Vec::<ChatBlockItem>::new(),
                    ))));
                    if let Some(goal) = paused {
                        apply_goal_form(app, Some(&goal));
                    }
                }
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Info,
                    "Chat",
                    "Turno detenido.",
                );
            },
        );
    }

    /// Crea o edita y persiste el objetivo de la sesión activa.
    pub fn save_chat_goal(
        &self,
        workspace_id: String,
        session_id: String,
        text: String,
        max_turns: String,
        max_cost: String,
    ) {
        let state = Arc::clone(&self.state);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let existing = chat_ui::session_goal(&state, &workspace_id, &session_id);
                    let goal = chat_ui::build_goal(
                        existing.as_ref(),
                        &text,
                        &max_turns,
                        &max_cost,
                        now_ms() as i64,
                    )?;
                    state.set_session_goal(
                        &chat_ui::session_goal_key(&workspace_id, &session_id),
                        Some(serialize_goal(&goal)),
                    )?;
                    Ok(goal)
                })
                .await
                .map_err(|err| format!("No se pudo guardar el objetivo: {err}"))?
            },
            move |app, goal| {
                apply_goal_form(app, Some(&goal));
                app.set_chat_goal_editing(false);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Chat",
                    "Objetivo guardado.",
                );
            },
        );
    }

    /// Borra el objetivo persistido de la sesión activa.
    pub fn remove_chat_goal(&self, workspace_id: String, session_id: String) {
        let state = Arc::clone(&self.state);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    state.set_session_goal(
                        &chat_ui::session_goal_key(&workspace_id, &session_id),
                        None,
                    )
                })
                .await
                .map_err(|err| format!("No se pudo quitar el objetivo: {err}"))?
            },
            move |app, ()| {
                apply_goal_form(app, None);
                app.set_chat_goal_editing(false);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Info,
                    "Chat",
                    "Objetivo eliminado.",
                );
            },
        );
    }

    /// Cancela la suscripción SSE del chat activo, si la hay.
    pub fn stop_chat_stream(&self) {
        stop_chat_stream_handle(&self.chat_stream);
    }

    /// Carga la lista de sesiones del workspace y, si hay una seleccionada,
    /// su historial, permisos y formularios pendientes. Reinicia el stream SSE.
    pub fn load_chat(&self, workspace_id: String, selected_session: Option<String>) {
        self.stop_chat_stream();
        let state = Arc::clone(&self.state);
        let state_for_stream = Arc::clone(&self.state);
        let handle = self.handle.clone();
        let window = self.window.clone();
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        let chat_stream = Arc::clone(&self.chat_stream);
        let workspace_for_stream = workspace_id.clone();
        self.spawn(
            async move {
                chat_ui::refresh_chat(&state, &workspace_id, selected_session.as_deref()).await
            },
            move |app, snapshot| {
                if selected_workspace_id(app).as_deref() != Some(snapshot.workspace_id.as_str()) {
                    return;
                }
                apply_chat_snapshot(app, &snapshot);
                if snapshot.status.is_empty()
                    && let Some(session_id) = snapshot.active_session.clone()
                {
                    ensure_chat_stream(
                        handle,
                        state_for_stream,
                        notify_state,
                        window,
                        notices,
                        toasts,
                        chat_stream,
                        workspace_for_stream.clone(),
                        session_id,
                    );
                }
            },
        );
    }

    /// Crea una sesión nueva en el servidor del workspace y la abre.
    pub fn new_chat_session(&self, workspace_id: String) {
        self.stop_chat_stream();
        let state = Arc::clone(&self.state);
        let state_for_stream = Arc::clone(&self.state);
        let handle = self.handle.clone();
        let window = self.window.clone();
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        let chat_stream = Arc::clone(&self.chat_stream);
        let workspace_for_stream = workspace_id.clone();
        self.spawn(
            async move { chat_ui::create_chat_session(&state, &workspace_id).await },
            move |app, snapshot| {
                if selected_workspace_id(app).as_deref() != Some(snapshot.workspace_id.as_str()) {
                    return;
                }
                apply_chat_snapshot(app, &snapshot);
                if snapshot.status.is_empty() && snapshot.active_session.is_some() {
                    app.set_chat_input("".into());
                    app.set_chat_form_answer("".into());
                    if let Some(session_id) = snapshot.active_session.clone() {
                        ensure_chat_stream(
                            handle,
                            state_for_stream,
                            notify_state,
                            window,
                            notices,
                            toasts,
                            chat_stream,
                            workspace_for_stream.clone(),
                            session_id,
                        );
                    }
                }
            },
        );
    }

    /// Envía un mensaje a la sesión activa y recarga historial y solicitudes.
    pub fn send_chat_message(&self, workspace_id: String, session_id: String, text: String) {
        let state = Arc::clone(&self.state);
        let state_for_stream = Arc::clone(&self.state);
        let handle = self.handle.clone();
        let window = self.window.clone();
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        let chat_stream = Arc::clone(&self.chat_stream);
        let workspace_for_stream = workspace_id.clone();
        let session_for_stream = session_id.clone();
        self.spawn(
            async move {
                chat_ui::send_chat_message(&state, &workspace_id, &session_id, &text).await
            },
            move |app, snapshot| {
                if selected_workspace_id(app).as_deref() != Some(snapshot.workspace_id.as_str()) {
                    return;
                }
                let sent = snapshot.status.is_empty();
                apply_chat_snapshot(app, &snapshot);
                if sent {
                    app.set_chat_input("".into());
                    ensure_chat_stream(
                        handle,
                        state_for_stream,
                        notify_state,
                        window,
                        notices,
                        toasts,
                        chat_stream,
                        workspace_for_stream,
                        session_for_stream,
                    );
                }
            },
        );
    }

    /// Responde a un permiso pendiente de la sesión activa.
    pub fn chat_permission_decision(
        &self,
        workspace_id: String,
        session_id: String,
        request_id: String,
        decision: String,
    ) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                chat_ui::reply_chat_permission(
                    &state,
                    &workspace_id,
                    &session_id,
                    &request_id,
                    &decision,
                    None,
                )
                .await
            },
            move |app, snapshot| {
                if selected_workspace_id(app).as_deref() == Some(snapshot.workspace_id.as_str()) {
                    apply_chat_snapshot(app, &snapshot);
                }
            },
        );
    }

    /// Responde a un formulario pendiente usando sus valores por defecto y el
    /// JSON opcional escrito en la ventana.
    pub fn chat_form_reply(
        &self,
        workspace_id: String,
        session_id: String,
        form_id: String,
        answer_json: String,
    ) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                chat_ui::reply_chat_form(
                    &state,
                    &workspace_id,
                    &session_id,
                    &form_id,
                    &answer_json,
                )
                .await
            },
            move |app, snapshot| {
                if selected_workspace_id(app).as_deref() != Some(snapshot.workspace_id.as_str()) {
                    return;
                }
                apply_chat_snapshot(app, &snapshot);
                if snapshot.status.is_empty() {
                    app.set_chat_form_answer("".into());
                }
            },
        );
    }

    /// Cancela un formulario pendiente de la sesión activa.
    pub fn chat_form_cancel(&self, workspace_id: String, session_id: String, form_id: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                chat_ui::cancel_chat_form(&state, &workspace_id, &session_id, &form_id).await
            },
            move |app, snapshot| {
                if selected_workspace_id(app).as_deref() == Some(snapshot.workspace_id.as_str()) {
                    apply_chat_snapshot(app, &snapshot);
                }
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
    pub fn save_settings(&self, form: SettingsForm) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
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
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Ajustes",
                    "Ajustes guardados.",
                );
            },
        );
    }

    /// Comprueba si hay una release más reciente. La comprobación automática
    /// del arranque ignora los fallos y la ausencia de actualización; la
    /// manual refleja el resultado en el diálogo «Acerca de».
    pub fn check_updates(&self, manual: bool) {
        let pending = Arc::clone(&self.pending_update);
        let weak = self.window.clone();
        self.handle.spawn(async move {
            let outcome = updater::check_for_update().await;
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else {
                    return;
                };
                match outcome {
                    Ok(Some(info)) => {
                        *lock_pending_update(&pending) = Some(info.clone());
                        app.set_update_version(info.version.into());
                        app.set_update_current_version(info.current_version.into());
                        app.set_update_notes(info.notes.into());
                        app.set_update_status("Puedes aplazarlo".into());
                        app.set_update_busy(false);
                        app.set_update_installed(false);
                        app.set_update_error(false);
                        app.set_update_visible(true);
                    }
                    Ok(None) => {
                        if manual {
                            app.set_about_update_status(
                                format!("Estás en la última versión ({}).", updater::current_version())
                                    .into(),
                            );
                        }
                    }
                    Err(error) => {
                        if manual {
                            app.set_about_update_status(
                                format!("No se pudo comprobar: {error}").into(),
                            );
                        }
                    }
                }
            });
        });
    }

    /// Descarga el instalador de la actualización pendiente y lo lanza.
    pub fn install_update(&self) {
        let info = match lock_pending_update(&self.pending_update).clone() {
            Some(info) => info,
            None => return,
        };
        if let Some(app) = self.window.upgrade() {
            app.set_update_busy(true);
            app.set_update_error(false);
            app.set_update_status("Descargando instalador…".into());
        }
        let weak = self.window.clone();
        self.handle.spawn(async move {
            let outcome = updater::download_and_launch(&info).await;
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else {
                    return;
                };
                app.set_update_busy(false);
                match outcome {
                    Ok(_) => {
                        app.set_update_installed(true);
                        app.set_update_error(false);
                        app.set_update_status(
                            "Instalador lanzado. Sigue las instrucciones y reinicia la aplicación."
                                .into(),
                        );
                    }
                    Err(error) => {
                        app.set_update_installed(false);
                        app.set_update_error(true);
                        app.set_update_status(error.into());
                    }
                }
            });
        });
    }

    /// Cierra el aviso de actualización salvo que haya una descarga en curso.
    pub fn dismiss_update(&self) {
        let Some(app) = self.window.upgrade() else {
            return;
        };
        if app.get_update_busy() {
            return;
        }
        app.set_update_visible(false);
        app.set_update_status("".into());
        app.set_update_error(false);
        app.set_update_installed(false);
        *lock_pending_update(&self.pending_update) = None;
    }

    /// Crea o actualiza un perfil, refresca listas y rellena el formulario con
    /// el manifiesto guardado.
    pub fn save_profile(&self, form: ProfileForm) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || profiles_ui::save_profile(&state, &form))
                    .await
                    .map_err(|err| format!("No se pudo guardar el perfil: {err}"))?
            },
            move |app, saved| {
                apply_saved_profile(app, &saved, &notices);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Perfil",
                    "Perfil guardado.",
                );
            },
        );
    }

    /// Duplica el perfil indicado con los datos del formulario como destino.
    pub fn duplicate_profile(&self, source_id: String, form: ProfileForm) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    profiles_ui::duplicate_profile(&state, &source_id, &form)
                })
                .await
                .map_err(|err| format!("No se pudo duplicar el perfil: {err}"))?
            },
            move |app, saved| {
                apply_saved_profile(app, &saved, &notices);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Perfil",
                    "Perfil duplicado.",
                );
            },
        );
    }

    /// Borra un perfil y refresca listas y selección.
    pub fn delete_profile(&self, id: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || profiles_ui::delete_profile(&state, &id))
                    .await
                    .map_err(|err| format!("No se pudo borrar el perfil: {err}"))?
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
                sync_profile_form(app);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Perfil",
                    "Perfil borrado.",
                );
            },
        );
    }

    /// Crea o actualiza un subperfil y refresca listas y formulario.
    pub fn save_subprofile(&self, form: SubprofileForm) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || profiles_ui::save_subprofile(&state, &form))
                    .await
                    .map_err(|err| format!("No se pudo guardar el subperfil: {err}"))?
            },
            move |app, saved| {
                apply_saved_subprofile(app, &saved, &notices);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Subperfil",
                    "Subperfil guardado.",
                );
            },
        );
    }

    /// Borra un subperfil y refresca listas y selección.
    pub fn delete_subprofile(&self, id: String) {
        let state = Arc::clone(&self.state);
        let notices = Arc::clone(&self.notices);
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || profiles_ui::delete_subprofile(&state, &id))
                    .await
                    .map_err(|err| format!("No se pudo borrar el subperfil: {err}"))?
            },
            move |app, bootstrap| {
                apply_bootstrap_to_window(app, &bootstrap, &notices);
                sync_subprofile_form(app);
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "Subperfil",
                    "Subperfil borrado.",
                );
            },
        );
    }

    /// Lanza el coordinador de la feature seleccionada.
    pub fn launch_coordinator(&self, id: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move { coordinator_ui::launch_coordinator(state, id, None, now_ms()).await },
            |app, result| {
                apply_features_snapshot(app, &result.snapshot);
                set_feature_result(app, result.summary, false);
            },
        );
    }

    /// Aprueba la descomposición editada de la feature seleccionada.
    pub fn approve_decomposition(&self, id: String, content: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    coordinator_ui::approve_decomposition(&state, &id, &content, now_ms())
                })
                .await
                .map_err(|err| format!("No se pudo aprobar la descomposición: {err}"))?
            },
            |app, result| {
                apply_features_snapshot(app, &result.snapshot);
                set_feature_result(app, result.summary, false);
            },
        );
    }

    /// Recarga las delegaciones del workspace seleccionado.
    pub fn refresh_delegations(&self) {
        let workspace_id = self
            .window
            .upgrade()
            .and_then(|app| selected_workspace_id(&app))
            .unwrap_or_default();
        self.load_delegations(workspace_id);
    }

    fn load_delegations(&self, workspace_id: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    delegations_ui::refresh(&state, &workspace_id)
                })
                .await
                .map_err(|err| format!("No se pudieron cargar las delegaciones: {err}"))?
            },
            |app, snapshot| {
                apply_delegations_snapshot(app, &snapshot);
                app.set_delegations_result("".into());
            },
        );
    }

    /// Crea una delegación validada en el workspace y refresca la lista.
    pub fn create_delegation(&self, workspace_id: String, form: DelegationForm) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    delegations_ui::create(&state, &workspace_id, &form, now_ms() as i64)
                })
                .await
                .map_err(|err| format!("No se pudo crear la delegación: {err}"))?
            },
            |app, saved| {
                apply_delegations_snapshot(app, &saved.snapshot);
                app.set_delegations_result(saved.summary.into());
                app.set_delegation_parent("".into());
                app.set_delegation_task("".into());
                app.set_delegation_context("".into());
                app.set_delegation_acceptance("".into());
                app.set_delegation_agent("".into());
                app.set_delegation_budget("".into());
                app.set_delegation_model("".into());
            },
        );
    }

    /// Lista las carreras persistidas y sus corridas para la seleccionada.
    pub fn refresh_races(&self) {
        let selected = self
            .window
            .upgrade()
            .and_then(|app| selected_race_id(&app));
        self.load_races(selected);
    }

    /// Selecciona una carrera por id y recarga sus corridas.
    pub fn select_race(&self, id: String) {
        self.load_races(Some(id));
    }

    fn load_races(&self, selected: Option<String>) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    race_ui::refresh(&state, race_ui::boot_id(), now_ms() as i64)
                })
                .await
                .map_err(|err| format!("No se pudieron cargar las carreras: {err}"))?
            },
            move |app, snapshot| {
                apply_race_snapshot(app, &snapshot, selected.as_deref());
                app.set_race_result("".into());
                app.set_race_result_is_error(false);
            },
        );
    }

    /// Crea una carrera con el formulario y selecciona la nueva.
    pub fn create_race(&self, workspace_id: String, form: RaceForm) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    race_ui::create(
                        &state,
                        &workspace_id,
                        &form,
                        race_ui::boot_id(),
                        now_ms() as i64,
                    )
                })
                .await
                .map_err(|err| format!("No se pudo crear la carrera: {err}"))?
            },
            |app, saved| {
                apply_race_snapshot(app, &saved.snapshot, Some(&saved.race.id));
                set_race_result(app, saved.summary, false);
                app.set_race_prompt("".into());
                app.set_race_models("".into());
                app.set_race_agent("".into());
                app.set_race_estimate("".into());
                app.set_race_confirm_visible(false);
            },
        );
    }

    /// Estima el coste de la carrera del formulario con el catálogo de modelos.
    pub fn estimate_race(&self, prompt: String, models: String) {
        self.spawn(
            async move {
                let details = crate::core::commands::library::list_available_models()
                    .await
                    .map_err(|err| format!("No se pudo estimar el coste: {err}"))?;
                race_ui::estimate_form(&prompt, &models, &details)
            },
            |app, estimate| app.set_race_estimate(estimate.into()),
        );
    }

    /// Prepara la confirmación de elegir ganadora o descartar una corrida.
    pub fn preview_race_action(&self, race_id: String, run_id: String, action: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    race_ui::preview_action(&state, &race_id, &run_id, &action)
                })
                .await
                .map_err(|err| format!("No se pudo preparar la acción: {err}"))?
            },
            |app, confirm| {
                app.set_race_confirm_title(confirm.title.into());
                app.set_race_confirm_text(confirm.text.into());
                app.set_race_confirm_race(confirm.race_id.into());
                app.set_race_confirm_run(confirm.run_id.into());
                app.set_race_confirm_action(confirm.action.into());
                app.set_race_confirm_visible(true);
            },
        );
    }

    /// Aplica la acción de carrera confirmada y refresca su estado.
    pub fn apply_race_action(&self, race_id: String, run_id: String, action: String) {
        let state = Arc::clone(&self.state);
        let selected = race_id.clone();
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    race_ui::apply_action(
                        &state,
                        &race_id,
                        &run_id,
                        &action,
                        race_ui::boot_id(),
                        now_ms() as i64,
                    )
                })
                .await
                .map_err(|err| format!("No se pudo aplicar la acción: {err}"))?
            },
            move |app, result| {
                apply_race_snapshot(app, &result.snapshot, Some(&selected));
                app.set_race_confirm_visible(false);
                app.set_race_confirm_title("".into());
                app.set_race_confirm_text("".into());
                app.set_race_confirm_race("".into());
                app.set_race_confirm_run("".into());
                app.set_race_confirm_action("".into());
                set_race_result(app, result.message, false);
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
        let toasts = Arc::clone(&self.toasts);
        let notify_state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    profiles_ui::save_agents(&state, &scope, &target, fallback.as_deref(), content)
                })
                .await
                .map_err(|err| format!("No se pudo guardar AGENTS.md: {err}"))?
            },
            move |app, ()| {
                {
                    let mut state = lock_notices(&notices);
                    state.apply(NoticeEvent::Dismiss);
                    render_notice(app, &state);
                }
                push_toast(
                    app,
                    &toasts,
                    state_notifications_enabled(&notify_state),
                    ToastKind::Success,
                    "AGENTS.md",
                    "AGENTS.md guardado.",
                );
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

    /// Abre la terminal del workspace si no existe ya y pinta su snapshot.
    pub fn open_terminal(&self, workspace_id: String, rows: u16, cols: u16) {
        self.open_terminal_with(workspace_id, rows, cols, false);
    }

    /// Cierra la terminal actual (si existe) y abre una nueva.
    pub fn restart_terminal(&self, workspace_id: String, rows: u16, cols: u16) {
        self.open_terminal_with(workspace_id, rows, cols, true);
    }

    fn open_terminal_with(&self, workspace_id: String, rows: u16, cols: u16, restart: bool) {
        let (session_id, old_session, must_spawn) = {
            let mut manager = terminal_ui::lock_terminals(&self.terminals);
            if restart {
                let (session_id, old) = manager.begin_restart(&workspace_id, rows, cols);
                (session_id, old, true)
            } else {
                let (session_id, created) = manager.begin_open(&workspace_id, rows, cols);
                (session_id, None, created)
            }
        };
        let initial = {
            let manager = terminal_ui::lock_terminals(&self.terminals);
            manager.snapshot(&workspace_id)
        };
        if let Some(app) = self.window.upgrade()
            && selected_workspace_id(&app).as_deref() == Some(workspace_id.as_str())
            && app.get_dock_open() && app.get_dock_tab() == "terminal"
            && let Some(snapshot) = initial
        {
            apply_terminal_snapshot(&app, &snapshot);
        }
        if !must_spawn {
            return;
        }
        let state = Arc::clone(&self.state);
        let terminals_weak = Arc::downgrade(&self.terminals);
        let window_for_handler = self.window.clone();
        let session_for_handler = session_id.clone();
        let manager_for_handler = terminals_weak.clone();
        let workspace_for_blocking = workspace_id.clone();
        let workspace_for_result = workspace_id.clone();
        let session_for_result = session_id.clone();
        let manager_for_failure = terminals_weak;
        let window_for_failure = self.window.clone();
        let future = async move {
            let result = tokio::task::spawn_blocking(move || -> Result<PtySession, String> {
                if let Some(mut old) = old_session {
                    old.close();
                }
                let cwd = terminal_ui::workspace_cwd(&state, &workspace_for_blocking)?;
                PtySession::spawn(&cwd, rows, cols, move |event| {
                    handle_terminal_event(
                        &manager_for_handler,
                        &window_for_handler,
                        &session_for_handler,
                        event,
                    );
                })
            })
            .await
            .map_err(|err| format!("No se pudo abrir la terminal: {err}"))?;
            match result {
                Ok(session) => Ok((workspace_for_result, session_for_result, session)),
                Err(error) => {
                    if let Some(manager) = manager_for_failure.upgrade() {
                        let mut guard = terminal_ui::lock_terminals(&manager);
                        let _ = guard.fail_open(&workspace_for_result, &session_for_result, &error);
                    }
                    schedule_terminal_paint(
                        manager_for_failure,
                        window_for_failure,
                        workspace_for_result.clone(),
                    );
                    Err(error)
                }
            }
        };
        let terminals_for_cb = Arc::clone(&self.terminals);
        self.spawn(future, move |app, (workspace_id, session_id, session)| {
            let pid = session.pid();
            let outcome = {
                let mut manager = terminal_ui::lock_terminals(&terminals_for_cb);
                manager.attach(&workspace_id, &session_id, session, pid)
            };
            match outcome {
                Ok(snapshot) => {
                    if selected_workspace_id(app).as_deref() == Some(workspace_id.as_str())
                        && app.get_dock_open() && app.get_dock_tab() == "terminal"
                    {
                        apply_terminal_snapshot(app, &snapshot);
                    }
                }
                Err(session) => drop(session),
            }
        });
    }

    /// Cierra la PTY del workspace y limpia el panel de la terminal.
    pub fn close_terminal(&self, workspace_id: &str) {
        let (existed, session) = {
            let mut manager = terminal_ui::lock_terminals(&self.terminals);
            manager.take_session(workspace_id)
        };
        if !existed {
            self.report_error("No hay terminal abierta para este workspace".into());
            return;
        }
        if let Some(app) = self.window.upgrade()
            && selected_workspace_id(&app).as_deref() == Some(workspace_id)
            && app.get_dock_open() && app.get_dock_tab() == "terminal"
        {
            clear_terminal_view(&app);
        }
        if let Some(mut session) = session {
            let handle = self.handle.clone();
            handle.spawn(async move {
                let _ = tokio::task::spawn_blocking(move || session.close()).await;
            });
        }
    }

    pub fn write_terminal_input(&self, workspace_id: &str, bytes: &[u8]) -> Result<(), String> {
        let manager = terminal_ui::lock_terminals(&self.terminals);
        manager.write_input(workspace_id, bytes)
    }

    pub fn resize_terminal(&self, workspace_id: &str, rows: u16, cols: u16) -> Result<(), String> {
        let snapshot = {
            let mut manager = terminal_ui::lock_terminals(&self.terminals);
            manager.resize(workspace_id, rows, cols)?
        };
        if let Some(app) = self.window.upgrade()
            && selected_workspace_id(&app).as_deref() == Some(workspace_id)
        {
            apply_terminal_snapshot(&app, &snapshot);
        }
        Ok(())
    }

    /// Cierra todas las PTY vivas antes de salir de la aplicación.
    pub fn shutdown_terminals(&self) {
        let sessions = {
            let mut manager = terminal_ui::lock_terminals(&self.terminals);
            manager.take_all_sessions()
        };
        for mut session in sessions {
            session.close();
        }
    }

    /// Sondea la URL del preview y pinta estado/mensaje/aviso. Si llega un
    /// sondeo viejo después de uno nuevo se descarta por generación.
    pub fn probe_preview(&self, url: String) {
        let generation = self
            .preview_probe_generation
            .fetch_add(1, Ordering::SeqCst)
            + 1;
        let generation_for_cb = Arc::clone(&self.preview_probe_generation);
        let notices = Arc::clone(&self.notices);
        if let Some(app) = self.window.upgrade() {
            app.set_preview_result("Comprobando la aplicación…".into());
            app.set_preview_ready(false);
            app.set_preview_result_error(false);
            app.set_preview_warning("".into());
            app.set_preview_frame_blocked(false);
        }
        let target = url.clone();
        self.spawn(
            async move {
                let probe =
                    tokio::task::spawn_blocking(move || preview_cmd::preview_probe(target))
                        .await
                        .map_err(|err| format!("No se pudo sondear el preview: {err}"))?;
                Ok((url, probe, generation))
            },
            move |app, (url, probe, generation)| {
                if generation_for_cb.load(Ordering::SeqCst) != generation {
                    return;
                }
                let view = preview_ui::probe_view(&probe);
                app.set_preview_result(view.message.clone().into());
                app.set_preview_ready(view.ready);
                app.set_preview_result_error(!view.ready);
                app.set_preview_warning(view.warning.into());
                app.set_preview_frame_blocked(probe.frame_blocked);
                if !view.ready {
                    let mut state = lock_notices(&notices);
                    state.apply(NoticeEvent::ActionFailed(format!("{url}: {}", view.message)));
                    render_notice(app, &state);
                }
            },
        );
    }

    /// Abre la URL del preview en el navegador externo del sistema.
    pub fn open_preview_external(&self, url: String) {
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || preview_cmd::open_external(url))
                    .await
                    .map_err(|err| format!("No se pudo abrir el navegador: {err}"))?
            },
            |_app, ()| {},
        );
    }

    /// Arranca el proxy local del preview y muestra la sesión con su token.
    /// Si había otro proxy abierto en la UI, se detiene al arrancar el nuevo.
    pub fn start_preview_proxy(&self, url: String, app_origin: String) {
        let old_token = self
            .window
            .upgrade()
            .map(|app| app.get_preview_proxy_token().to_string())
            .unwrap_or_default();
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || {
                    let session =
                        preview_cmd::preview_proxy_start(&state, url, app_origin)?;
                    if !old_token.is_empty() {
                        let _ = preview_cmd::preview_proxy_stop(&state, old_token);
                    }
                    Ok(session)
                })
                .await
                .map_err(|err| format!("No se pudo iniciar el proxy del preview: {err}"))?
            },
            |app, session| {
                app.set_preview_proxy_token(session.token.clone().into());
                app.set_preview_proxy_base_url(session.base_url.clone().into());
                app.set_preview_proxy_origin(session.proxy_origin.clone().into());
                app.set_preview_proxy_nonce(session.nonce.clone().into());
                app.set_preview_proxy_active(true);
                app.set_preview_proxy_result(format!(
                    "Proxy activo · {} (token de sesión generado)",
                    session.proxy_origin
                )
                .into());
            },
        );
    }

    /// Detiene el proxy de preview por su token y limpia la sesión visible.
    pub fn stop_preview_proxy(&self, token: String) {
        let state = Arc::clone(&self.state);
        self.spawn(
            async move {
                tokio::task::spawn_blocking(move || preview_cmd::preview_proxy_stop(&state, token))
                    .await
                    .map_err(|err| format!("No se pudo detener el proxy del preview: {err}"))?
            },
            |app, ()| {
                app.set_preview_proxy_token("".into());
                app.set_preview_proxy_base_url("".into());
                app.set_preview_proxy_origin("".into());
                app.set_preview_proxy_nonce("".into());
                app.set_preview_proxy_active(false);
                app.set_preview_proxy_result("Proxy detenido.".into());
            },
        );
    }

    /// Carga una imagen local o remota, la decodifica y la pinta en Slint.
    pub fn load_preview_media(&self, source: String) {
        self.spawn(
            async move {
                let media = preview_ui::load_media(&source).await?;
                Ok((media, source))
            },
            |app, (media, source)| {
                app.set_preview_media_image(preview_ui::to_slint_image(&media));
                app.set_preview_media_meta(media.meta().into());
                app.set_preview_media_visible(true);
                app.set_preview_media_result(format!("Imagen cargada desde {source}").into());
            },
        );
    }

    /// Detiene todos los proxies de preview vivos antes de salir.
    pub fn shutdown_previews(&self) {
        let tokens: Vec<String> = match self.state.preview_proxies.lock() {
            Ok(proxies) => proxies.keys().cloned().collect(),
            Err(poisoned) => poisoned.into_inner().keys().cloned().collect(),
        };
        for token in tokens {
            let _ = preview_cmd::preview_proxy_stop(&self.state, token);
        }
    }

    fn report_error(&self, message: String) {
        let Some(app) = self.window.upgrade() else {
            return;
        };
        let mut state = lock_notices(&self.notices);
        state.apply(NoticeEvent::ActionFailed(message));
        render_notice(&app, &state);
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
        let toasts = Arc::clone(&self.toasts);
        let state = Arc::clone(&self.state);
        self.handle.spawn(async move {
            let outcome = action.await;
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else {
                    return;
                };
                match outcome {
                    Ok(value) => on_ok(&app, value),
                    Err(error) => {
                        let mut notice_state = lock_notices(&notices);
                        notice_state.apply(NoticeEvent::ActionFailed(error.clone()));
                        render_notice(&app, &notice_state);
                        drop(notice_state);
                        push_toast(
                            &app,
                            &toasts,
                            state_notifications_enabled(&state),
                            ToastKind::Error,
                            "Error",
                            &error,
                        );
                    }
                }
            });
        });
    }
}

fn apply_imported_session(
    app: &AppWindow,
    toasts: &Arc<Mutex<NotificationQueue>>,
    notify_state: &Arc<AppState>,
    imported: ImportedSession,
) {
    let result = format!("Fichero importado desde {}", imported.path);
    app.set_session_file_path(imported.path.into());
    app.set_session_file_contents(imported.contents.into());
    app.set_session_file_overwrite_pending(false);
    app.set_session_file_result(result.clone().into());
    push_toast(
        app,
        toasts,
        state_notifications_enabled(notify_state),
        ToastKind::Success,
        "Archivo de sesión",
        &result,
    );
}

fn apply_export_outcome(
    app: &AppWindow,
    toasts: &Arc<Mutex<NotificationQueue>>,
    notify_state: &Arc<AppState>,
    outcome: ExportOutcome,
) {
    match outcome {
        ExportOutcome::Saved(path) => {
            let result = format!("Fichero exportado en {path}");
            app.set_session_file_path(path.into());
            app.set_session_file_overwrite_pending(false);
            app.set_session_file_result(result.clone().into());
            push_toast(
                app,
                toasts,
                state_notifications_enabled(notify_state),
                ToastKind::Success,
                "Archivo de sesión",
                &result,
            );
        }
        ExportOutcome::Exists(path) => {
            app.set_session_file_path(path.clone().into());
            app.set_session_file_overwrite_pending(true);
            app.set_session_file_result(format!("Ya existe un archivo en {path}").into());
        }
    }
}

/// Muestra un error de arranque aunque no haya llegado a existir `AppRuntime`.
pub fn show_error_banner(window: &AppWindow, message: impl Into<String>) {
    let mut state = NoticeState::default();
    state.apply(NoticeEvent::ActionFailed(message.into()));
    render_notice(window, &state);
}

fn handle_terminal_event(
    manager: &std::sync::Weak<Mutex<terminal_ui::TerminalManager>>,
    window: &Weak<AppWindow>,
    session_id: &str,
    event: PtyEvent,
) {
    let Some(manager) = manager.upgrade() else {
        return;
    };
    let workspace_id = {
        let mut guard = terminal_ui::lock_terminals(&manager);
        guard.handle_event(session_id, event)
    };
    let Some(workspace_id) = workspace_id else {
        return;
    };
    schedule_terminal_paint(Arc::downgrade(&manager), window.clone(), workspace_id);
}

fn schedule_terminal_paint(
    manager: std::sync::Weak<Mutex<terminal_ui::TerminalManager>>,
    window: Weak<AppWindow>,
    workspace_id: String,
) {
    let _ = slint::invoke_from_event_loop(move || {
        let Some(app) = window.upgrade() else {
            return;
        };
        let Some(manager) = manager.upgrade() else {
            return;
        };
        let snapshot = {
            let mut guard = terminal_ui::lock_terminals(&manager);
            let snapshot = guard.snapshot(&workspace_id);
            guard.clear_render_pending(&workspace_id);
            snapshot
        };
        let Some(snapshot) = snapshot else {
            return;
        };
        if selected_workspace_id(&app).as_deref() == Some(workspace_id.as_str())
            && app.get_dock_open() && app.get_dock_tab() == "terminal"
        {
            apply_terminal_snapshot(&app, &snapshot);
        }
    });
}

fn apply_terminal_snapshot(app: &AppWindow, snapshot: &terminal_ui::TerminalSnapshot) {
    app.set_terminal_status(snapshot.status.as_str().into());
    app.set_terminal_connected(snapshot.connected());
    app.set_terminal_lines(ModelRc::from(Rc::new(VecModel::from(
        snapshot.lines.clone(),
    ))));
    app.set_terminal_spans(ModelRc::from(Rc::new(VecModel::from(
        snapshot.spans.clone(),
    ))));
}

fn clear_terminal_view(app: &AppWindow) {
    app.set_terminal_status("Sin terminal".into());
    app.set_terminal_connected(false);
    app.set_terminal_lines(ModelRc::from(Rc::new(VecModel::from(
        Vec::<TerminalLineItem>::new(),
    ))));
    app.set_terminal_spans(ModelRc::from(Rc::new(VecModel::from(
        Vec::<TerminalSpanItem>::new(),
    ))));
}

fn apply_bootstrap_to_window(app: &AppWindow, bootstrap: &Bootstrap, notices: &Mutex<NoticeState>) {
    apply_appearance(app, &bootstrap.settings);
    apply_shortcuts_to_window(app, &bootstrap.settings);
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

fn apply_shortcuts_to_window(app: &AppWindow, settings: &crate::core::model::AppSettings) {
    let overrides = super::palette::shortcuts_from_settings(settings);
    let items: Vec<ShortcutItem> =
        super::palette::shortcut_labels(&overrides, super::palette::platform_name())
            .into_iter()
            .map(|(label, shortcut)| ShortcutItem {
                label: label.into(),
                shortcut: shortcut.into(),
            })
            .collect();
    app.set_settings_shortcuts(ModelRc::from(Rc::new(VecModel::from(items))));
    let platform = super::palette::platform_name();
    app.set_shortcut_panel_diff(
        super::palette::shortcut_label("panel.diff", &overrides, platform).into(),
    );
    app.set_shortcut_panel_terminal(
        super::palette::shortcut_label("panel.terminal", &overrides, platform).into(),
    );
    app.set_shortcut_panel_preview(
        super::palette::shortcut_label("panel.preview", &overrides, platform).into(),
    );
}

fn apply_changes_snapshot(app: &AppWindow, snapshot: &ChangesSnapshot) {
    let files = snapshot.file_items();
    let commits = snapshot.commit_items();
    app.set_changes_files(ModelRc::from(Rc::new(VecModel::from(files))));
    app.set_changes_commits(ModelRc::from(Rc::new(VecModel::from(commits))));
    app.set_changes_summary(snapshot.summary_text().into());
    app.set_changes_totals(snapshot.totals_text().into());
    app.set_changes_workspace_path(snapshot.project_path.clone().into());
    app.set_changes_push_label(snapshot.push_label().into());
}

fn chat_block_items(data: &[ChatBlockData]) -> Vec<ChatBlockItem> {
    data.iter()
        .map(|block| {
            let styled = slint::StyledText::from_markdown(&block.markdown)
                .unwrap_or_else(|_| slint::StyledText::from_plain_text(&block.text));
            ChatBlockItem {
                id: block.id.as_str().into(),
                role: block.role.as_str().into(),
                author: block.author.as_str().into(),
                kind: block.kind.as_str().into(),
                prefix: block.prefix.as_str().into(),
                text: block.text.as_str().into(),
                styled,
                language: block.language.as_str().into(),
                level: block.level,
                detail: block.detail.as_str().into(),
                first: block.first,
                streaming: block.streaming,
            }
        })
        .collect()
}

fn apply_goal_form(app: &AppWindow, goal: Option<&Goal>) {
    match goal {
        Some(goal) => {
            app.set_chat_goal_text(goal.text.as_str().into());
            app.set_chat_goal_max_turns(goal.max_turns.to_string().into());
            app.set_chat_goal_max_cost(
                goal.max_cost
                    .map(|cost| format!("{cost}"))
                    .unwrap_or_default()
                    .into(),
            );
            app.set_chat_goal_status(chat_ui::goal_summary(Some(goal)).into());
        }
        None => {
            app.set_chat_goal_text("".into());
            app.set_chat_goal_max_turns(DEFAULT_GOAL_TURNS.to_string().into());
            app.set_chat_goal_max_cost("".into());
            app.set_chat_goal_status("".into());
        }
    }
}

fn apply_chat_snapshot(app: &AppWindow, snapshot: &ChatSnapshot) {
    let previous_session = app.get_chat_selected_session().to_string();
    app.set_chat_sessions(ModelRc::from(Rc::new(VecModel::from(chat_ui::session_items(
        &snapshot.sessions,
    )))));
    app.set_chat_messages(ModelRc::from(Rc::new(VecModel::from(chat_ui::message_items(
        &snapshot.messages,
    )))));
    let blocks = chat_ui::block_data(&snapshot.messages, false);
    app.set_chat_blocks(ModelRc::from(Rc::new(VecModel::from(chat_block_items(&blocks)))));
    app.set_chat_stream_blocks(ModelRc::from(Rc::new(VecModel::from(Vec::<ChatBlockItem>::new()))));
    app.set_chat_busy(false);
    app.set_chat_permissions(ModelRc::from(Rc::new(VecModel::from(
        chat_ui::permission_items(&snapshot.permissions),
    ))));
    app.set_chat_forms(ModelRc::from(Rc::new(VecModel::from(chat_ui::form_items(
        &snapshot.forms,
    )))));
    let next_session = snapshot
        .active_session
        .clone()
        .unwrap_or_default();
    let session_changed = previous_session != next_session;
    app.set_chat_selected_session(next_session.into());
    app.set_chat_status(snapshot.status.clone().into());
    if session_changed || snapshot.goal.is_some() {
        apply_goal_form(app, snapshot.goal.as_ref());
        if session_changed {
            app.set_chat_goal_editing(false);
        }
    }
}

fn lock_chat_stream(
    chat_stream: &Mutex<Option<ChatStreamHandle>>,
) -> MutexGuard<'_, Option<ChatStreamHandle>> {
    chat_stream
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn stop_chat_stream_handle(chat_stream: &Mutex<Option<ChatStreamHandle>>) {
    let active = lock_chat_stream(chat_stream).take();
    if let Some(active) = active {
        let _ = active.cancel.send(true);
    }
}

/// Arranca la suscripción SSE de la sesión si no está ya activa.
#[allow(clippy::too_many_arguments)]
fn ensure_chat_stream(
    handle: tokio::runtime::Handle,
    state: Arc<AppState>,
    notify_state: Arc<AppState>,
    window: Weak<AppWindow>,
    notices: Arc<Mutex<NoticeState>>,
    toasts: Arc<Mutex<NotificationQueue>>,
    chat_stream: Arc<Mutex<Option<ChatStreamHandle>>>,
    workspace_id: String,
    session_id: String,
) {
    {
        let guard = lock_chat_stream(&chat_stream);
        if let Some(active) = guard.as_ref()
            && active.workspace_id == workspace_id
            && active.session_id == session_id
        {
            return;
        }
    }
    stop_chat_stream_handle(&chat_stream);
    let id = NEXT_CHAT_STREAM_ID.fetch_add(1, Ordering::Relaxed);
    let (cancel, receiver) = tokio::sync::watch::channel(false);
    {
        let mut guard = lock_chat_stream(&chat_stream);
        *guard = Some(ChatStreamHandle {
            id,
            workspace_id: workspace_id.clone(),
            session_id: session_id.clone(),
            cancel,
        });
    }
    handle.spawn(async move {
        run_chat_stream(
            id,
            state,
            notify_state,
            window,
            notices,
            toasts,
            chat_stream,
            workspace_id,
            session_id,
            receiver,
        )
        .await;
    });
}

fn send_stream_blocks(
    window: Weak<AppWindow>,
    workspace_id: &str,
    session_id: &str,
    blocks: Vec<ChatBlockData>,
    busy: bool,
) {
    let workspace_id = workspace_id.to_string();
    let session_id = session_id.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        let Some(app) = window.upgrade() else {
            return;
        };
        if selected_workspace_id(&app).as_deref() != Some(workspace_id.as_str()) {
            return;
        }
        if app.get_chat_selected_session().as_str() != session_id.as_str() {
            return;
        }
        app.set_chat_stream_blocks(ModelRc::from(Rc::new(VecModel::from(chat_block_items(
            &blocks,
        )))));
        app.set_chat_busy(busy);
    });
}

fn send_chat_snapshot(
    window: Weak<AppWindow>,
    workspace_id: &str,
    snapshot: ChatSnapshot,
) {
    let workspace_id = workspace_id.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        let Some(app) = window.upgrade() else {
            return;
        };
        if selected_workspace_id(&app).as_deref() != Some(workspace_id.as_str()) {
            return;
        }
        apply_chat_snapshot(&app, &snapshot);
    });
}

fn send_chat_banner(
    window: Weak<AppWindow>,
    notices: Arc<Mutex<NoticeState>>,
    toasts: Arc<Mutex<NotificationQueue>>,
    notify_state: Arc<AppState>,
    workspace_id: &str,
    message: String,
) {
    let workspace_id = workspace_id.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        let Some(app) = window.upgrade() else {
            return;
        };
        if selected_workspace_id(&app).as_deref() != Some(workspace_id.as_str()) {
            return;
        }
        show_action_error(&app, &notices, &toasts, &notify_state, message);
    });
}

fn send_chat_notice(
    window: Weak<AppWindow>,
    toasts: Arc<Mutex<NotificationQueue>>,
    notify_state: Arc<AppState>,
    workspace_id: &str,
    kind: ToastKind,
    title: &str,
    message: String,
) {
    let workspace_id = workspace_id.to_string();
    let title = title.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        let Some(app) = window.upgrade() else {
            return;
        };
        let workspace_name = app
            .get_workspaces()
            .iter()
            .find(|item| item.id.as_str() == workspace_id.as_str())
            .map(|item| item.name.to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| workspace_id.chars().take(6).collect());
        push_toast(
            &app,
            &toasts,
            state_notifications_enabled(&notify_state),
            kind,
            &format!("{title} · {workspace_name}"),
            &message,
        );
    });
}

#[allow(clippy::too_many_arguments)]
async fn run_chat_stream(
    id: u64,
    state: Arc<AppState>,
    notify_state: Arc<AppState>,
    window: Weak<AppWindow>,
    notices: Arc<Mutex<NoticeState>>,
    toasts: Arc<Mutex<NotificationQueue>>,
    chat_stream: Arc<Mutex<Option<ChatStreamHandle>>>,
    workspace_id: String,
    session_id: String,
    mut cancel: tokio::sync::watch::Receiver<bool>,
) {
    let mut stream_state = initial_chat_stream_state(Default::default());
    let mut last_banner_error: Option<String> = None;
    'connection: loop {
        if *cancel.borrow() {
            break;
        }
        let mut stream = match chat_ui::open_chat_event_stream(&state, &workspace_id).await {
            Ok(Some(stream)) => stream,
            Ok(None) => break,
            Err(error) => {
                send_chat_banner(
                    window.clone(),
                    notices.clone(),
                    toasts.clone(),
                    notify_state.clone(),
                    &workspace_id,
                    error,
                );
                break;
            }
        };
        loop {
            let event = tokio::select! {
                _ = cancel.changed() => {
                    if *cancel.borrow() {
                        break 'connection;
                    }
                    continue;
                }
                result = stream.next_event() => match result {
                    Ok(Some(event)) => event,
                    Ok(None) => break,
                    Err(error) => {
                        send_chat_banner(
                            window.clone(),
                            notices.clone(),
                            toasts.clone(),
                            notify_state.clone(),
                            &workspace_id,
                            error,
                        );
                        break 'connection;
                    }
                },
            };
            let before = stream_state.clone();
            let applied = apply_chat_event(&stream_state, &event, Some(&session_id));
            stream_state = applied.state;
            let changed = stream_state != before;
            if changed {
                if let Some(error) = stream_state.error.clone() {
                    if last_banner_error.as_deref() != Some(error.as_str()) {
                        last_banner_error = Some(error.clone());
                        send_chat_banner(
                            window.clone(),
                            notices.clone(),
                            toasts.clone(),
                            notify_state.clone(),
                            &workspace_id,
                            error,
                        );
                    }
                } else {
                    last_banner_error = None;
                }
                let blocks = chat_ui::streaming_block_data(&stream_state);
                send_stream_blocks(
                    window.clone(),
                    &workspace_id,
                    &session_id,
                    blocks,
                    stream_state.busy,
                );
            }
            match event.kind.as_str() {
                "session.idle" | "session.execution.succeeded" => send_chat_notice(
                    window.clone(),
                    toasts.clone(),
                    notify_state.clone(),
                    &workspace_id,
                    ToastKind::Success,
                    "Chat",
                    "Turno terminado.".into(),
                ),
                "session.execution.failed" => send_chat_notice(
                    window.clone(),
                    toasts.clone(),
                    notify_state.clone(),
                    &workspace_id,
                    ToastKind::Error,
                    "Chat",
                    stream_state
                        .error
                        .clone()
                        .unwrap_or_else(|| "El turno falló.".into()),
                ),
                "session.execution.interrupted" => send_chat_notice(
                    window.clone(),
                    toasts.clone(),
                    notify_state.clone(),
                    &workspace_id,
                    ToastKind::Info,
                    "Chat",
                    "Turno interrumpido.".into(),
                ),
                _ => {}
            }
            let needs_details = matches!(
                event.kind.as_str(),
                "permission.asked"
                    | "permission.replied"
                    | "form.created"
                    | "form.replied"
                    | "form.cancelled"
            );
            if event_requests_reload(&event, Some(&session_id)) || needs_details {
                match chat_ui::refresh_chat(&state, &workspace_id, Some(&session_id)).await {
                    Ok(snapshot) => {
                        stream_state = chat_stream_reducer(
                            &stream_state,
                            ChatStreamAction::StreamCleared,
                        );
                        send_chat_snapshot(window.clone(), &workspace_id, snapshot);
                    }
                    Err(error) => {
                        send_chat_banner(
                            window.clone(),
                            notices.clone(),
                            toasts.clone(),
                            notify_state.clone(),
                            &workspace_id,
                            error,
                        );
                    }
                }
            } else if event_touches_session_list(&event.kind) {
                // La lista de sesiones se refresca en el próximo reload; aquí
                // basta con no perder el hilo del stream.
            }
        }
        if *cancel.borrow() {
            break;
        }
        tokio::select! {
            _ = cancel.changed() => {
                if *cancel.borrow() {
                    break;
                }
            }
            _ = tokio::time::sleep(Duration::from_secs(1)) => {}
        }
    }
    let mut guard = lock_chat_stream(&chat_stream);
    if guard.as_ref().is_some_and(|active| active.id == id) {
        guard.take();
    }
}

fn apply_diff(app: &AppWindow, diff: &DiffView) {
    let items = diff.items();
    app.set_changes_diff_lines(ModelRc::from(Rc::new(VecModel::from(items))));
    app.set_changes_diff_title(diff.title().into());
    app.set_changes_diff_staged(diff.staged);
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
    app.set_settings_theme(form.theme.clone().into());
    app.set_settings_accent(form.accent.clone().into());
    app.set_settings_ui_font(form.ui_font.clone().into());
    app.set_settings_code_font(form.code_font.clone().into());
    app.set_settings_ui_scale(form.ui_scale.clone().into());
    app.set_settings_chat_scale(form.chat_scale.clone().into());
    app.set_settings_ui_weight(form.ui_weight.clone().into());
    app.set_settings_terminal_size(form.terminal_size.clone().into());
    app.set_settings_code_size(form.code_size.clone().into());
    app.set_settings_notifications(form.notifications);
    app.set_settings_response_style(form.response_style.clone().into());
    app.set_settings_response_style_custom(form.response_style_custom.clone().into());
    app.set_settings_reasoning_variant(form.reasoning_variant.clone().into());
}

/// Id de la feature seleccionada o en edición en la ventana.
pub fn selected_feature_id(app: &AppWindow) -> Option<String> {
    let id = app.get_feature_id().trim().to_string();
    if !id.is_empty() {
        return Some(id);
    }
    let index = app.get_selected_feature_index();
    if index < 0 {
        return None;
    }
    app.get_features()
        .row_data(index as usize)
        .map(|feature| feature.id.to_string())
        .filter(|id| !id.is_empty())
}

fn set_feature_result(app: &AppWindow, message: String, is_error: bool) {
    app.set_feature_result(message.into());
    app.set_feature_result_is_error(is_error);
}

fn set_race_result(app: &AppWindow, message: String, is_error: bool) {
    app.set_race_result(message.into());
    app.set_race_result_is_error(is_error);
}

/// Id de la carrera seleccionada en la lista de Slint.
pub fn selected_race_id(app: &AppWindow) -> Option<String> {
    let index = app.get_selected_race_index();
    if index < 0 {
        return None;
    }
    app.get_races()
        .row_data(index as usize)
        .map(|race| race.id.to_string())
        .filter(|id| !id.is_empty())
}

fn apply_delegations_snapshot(app: &AppWindow, snapshot: &DelegationSnapshot) {
    app.set_delegations(ModelRc::from(Rc::new(VecModel::from(
        delegations_ui::delegation_items(&snapshot.delegations),
    ))));
    app.set_delegations_workspace(snapshot.workspace_id.clone().into());
}

fn apply_race_snapshot(app: &AppWindow, snapshot: &RaceSnapshot, selected: Option<&str>) {
    let current = selected
        .map(str::to_string)
        .or_else(|| selected_race_id(app));
    let items = race_ui::race_items(&snapshot.races);
    let selected_index = current
        .as_deref()
        .and_then(|id| snapshot.races.iter().position(|race| race.id == id))
        .map(|index| index as i32)
        .unwrap_or(if snapshot.races.is_empty() { -1 } else { 0 });
    let selected_id = if selected_index >= 0 {
        snapshot
            .races
            .get(selected_index as usize)
            .map(|race| race.id.clone())
    } else {
        None
    };
    let runs = race_ui::run_items(&snapshot.races, selected_id.as_deref());
    app.set_races(ModelRc::from(Rc::new(VecModel::from(items))));
    app.set_selected_race_index(selected_index);
    app.set_race_runs(ModelRc::from(Rc::new(VecModel::from(runs))));
}

fn apply_features_snapshot(app: &AppWindow, snapshot: &FeatureSnapshot) {
    let items = features_ui::feature_items(&snapshot.features);
    let selected = match &snapshot.detail {
        Some(detail) => items
            .iter()
            .position(|item| item.id.as_str() == detail.feature.id.as_str())
            .map(|index| index as i32)
            .unwrap_or(-1),
        None => -1,
    };
    app.set_features(ModelRc::from(Rc::new(VecModel::from(items))));
    app.set_selected_feature_index(selected);
    match &snapshot.detail {
        Some(detail) => apply_feature_detail(app, detail),
        None => clear_feature_detail(app),
    }
}

fn apply_feature_detail(app: &AppWindow, detail: &features_ui::FeatureDetail) {
    let form = FeatureForm::from_feature(&detail.feature, &detail.instructions);
    app.set_feature_id(form.id.into());
    app.set_feature_name(form.name.into());
    app.set_feature_kind(form.kind.into());
    app.set_feature_brief(form.brief.into());
    app.set_feature_instructions(form.instructions.into());
    app.set_feature_root_name(form.root_name.into());
    app.set_feature_root_path(form.root_path.into());
    app.set_feature_targets(form.targets.into());
    app.set_feature_steps(ModelRc::from(Rc::new(VecModel::from(
        features_ui::step_items(&detail.feature),
    ))));
    app.set_feature_artifacts(ModelRc::from(Rc::new(VecModel::from(
        features_ui::artifact_items(&detail.artifacts),
    ))));
    let coordinator = coordinator_ui::view(&detail.feature, &detail.artifacts);
    app.set_coordinator_prompt(coordinator.prompt);
    app.set_coordinator_status(coordinator.status);
    app.set_coordinator_decomposition(coordinator.decomposition);
    app.set_coordinator_preview(coordinator.preview);
    app.set_coordinator_preview_ok(coordinator.preview_ok);
    app.set_coordinator_can_launch(coordinator.can_launch);
    app.set_coordinator_session_id(coordinator.session_id);
    app.set_feature_delete_preview_visible(false);
    app.set_feature_force_dirty(false);
    app.set_feature_delete_dirty_required(false);
    app.set_feature_delete_warning("".into());
    app.set_feature_delete_entries(ModelRc::from(Rc::new(VecModel::from(
        Vec::<crate::FeatureDeleteEntryItem>::new(),
    ))));
}

fn clear_feature_detail(app: &AppWindow) {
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
    app.set_feature_steps(ModelRc::from(Rc::new(VecModel::from(
        Vec::<crate::FeatureStepItem>::new(),
    ))));
    app.set_feature_artifacts(ModelRc::from(Rc::new(VecModel::from(
        Vec::<crate::FeatureArtifactItem>::new(),
    ))));
    app.set_coordinator_prompt("".into());
    app.set_coordinator_status("".into());
    app.set_coordinator_decomposition("".into());
    app.set_coordinator_preview("".into());
    app.set_coordinator_preview_ok(false);
    app.set_coordinator_can_launch(false);
    app.set_coordinator_session_id("".into());
    app.set_feature_delete_preview_visible(false);
    app.set_feature_force_dirty(false);
    app.set_feature_delete_dirty_required(false);
    app.set_feature_delete_warning("".into());
    app.set_feature_delete_entries(ModelRc::from(Rc::new(VecModel::from(
        Vec::<crate::FeatureDeleteEntryItem>::new(),
    ))));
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

fn show_action_error(
    app: &AppWindow,
    notices: &Mutex<NoticeState>,
    toasts: &Mutex<NotificationQueue>,
    notify_state: &AppState,
    message: String,
) {
    let mut state = lock_notices(notices);
    state.apply(NoticeEvent::ActionFailed(message.clone()));
    render_notice(app, &state);
    drop(state);
    push_toast(
        app,
        toasts,
        state_notifications_enabled(notify_state),
        ToastKind::Error,
        "Error",
        &message,
    );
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

fn lock_toasts(toasts: &Mutex<NotificationQueue>) -> MutexGuard<'_, NotificationQueue> {
    toasts
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_pending_update(
    pending: &Mutex<Option<updater::UpdateInfo>>,
) -> MutexGuard<'_, Option<updater::UpdateInfo>> {
    pending
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn state_notifications_enabled(state: &AppState) -> bool {
    state
        .settings
        .lock()
        .map(|settings| settings.notifications)
        .unwrap_or(false)
}

/// Encola un toast persistente, lo pinta y, si la preferencia está activa,
/// intenta además una notificación nativa sin bloquear el hilo de UI.
fn push_toast(
    app: &AppWindow,
    toasts: &Mutex<NotificationQueue>,
    native_enabled: bool,
    kind: ToastKind,
    title: &str,
    message: &str,
) {
    let toast = {
        let mut queue = lock_toasts(toasts);
        let toast = queue.push(kind, title, message);
        render_toasts(app, &queue);
        toast
    };
    if native_enabled {
        let title = toast.title.clone();
        let message = toast.message.clone();
        std::thread::spawn(move || {
            if let Err(error) = send_native(&title, &message) {
                eprintln!("[opentemplates] notificación nativa no disponible: {error}");
            }
        });
    }
}

fn render_toasts(app: &AppWindow, queue: &NotificationQueue) {
    let items: Vec<ToastItem> = queue
        .toasts()
        .iter()
        .map(|toast| ToastItem {
            id: toast.id as i32,
            kind: toast.kind.as_str().into(),
            title: toast.title.as_str().into(),
            message: toast.message.as_str().into(),
        })
        .collect();
    app.set_toasts(ModelRc::from(Rc::new(VecModel::from(items))));
}
