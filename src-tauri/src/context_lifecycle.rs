//! Ciclo de vida de los contextos: suspensión por inactividad y reanudación.
//!
//! Un contexto suspendido conserva sus dueños, su carpeta, su DB y su config;
//! solo pierde el proceso `opencode serve`. La decisión combina leases de la UI
//! con una sonda autoritativa al servidor antes de parar nada.

use std::collections::HashSet;
use std::fs;
use std::time::Duration;

use tauri::Manager;

use crate::context;
use crate::model::{ContextRuntimeInfo, ContextRuntimeState};
use crate::resources;
use crate::server::{self, ContextProcessState, ServerHandle};
use crate::state::AppState;

/// Cada cuánto se revisa la inactividad.
pub const TICK_MS: u64 = 30_000;
/// Un lease de la UI caduca si no se renueva.
pub const LEASE_TTL_MS: u64 = 10 * 60 * 1000;
/// Timeout de cada consulta de la sonda de actividad.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Lo que la sonda encuentra trabajando en un contexto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActivitySignal {
    pub running_sessions: usize,
    pub pending_permissions: usize,
    pub pending_forms: usize,
    pub terminals: usize,
}

impl ActivitySignal {
    pub fn is_busy(&self) -> bool {
        self.running_sessions > 0
            || self.pending_permissions > 0
            || self.pending_forms > 0
            || self.terminals > 0
    }
}

/// Decisión pura del temporizador.
pub fn should_suspend(
    enabled: bool,
    now: u64,
    last_activity_at: u64,
    timeout_ms: u64,
    active_leases: usize,
    signal: &ActivitySignal,
) -> bool {
    enabled
        && timeout_ms > 0
        && active_leases == 0
        && now.saturating_sub(last_activity_at) >= timeout_ms
        && !signal.is_busy()
}

/// Qué hacer al pedir un servidor para una huella.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartPlan {
    Reuse,
    Wait,
    Resume {
        workspaces: Vec<String>,
        features: Vec<String>,
    },
    Spawn,
}

/// Planifica el arranque sin tocar el mapa. La serialización real la hace el
/// mutex de ciclo de vida de `AppState`.
pub fn plan_start(handle: Option<&ServerHandle>) -> StartPlan {
    match handle {
        Some(handle) if handle.state == ContextProcessState::Active => StartPlan::Reuse,
        Some(handle) if handle.state == ContextProcessState::Starting => StartPlan::Wait,
        Some(handle) => StartPlan::Resume {
            workspaces: handle.workspaces.clone(),
            features: handle.features.clone(),
        },
        None => StartPlan::Spawn,
    }
}

/// Hidrata como suspendidos los contextos con dueños que siguen existiendo.
/// Se usa al arrancar la app, cuando ningún proceso de opencode sigue vivo.
pub fn hydrate_suspended(state: &AppState) -> Result<usize, String> {
    let live_workspaces: HashSet<String> = state
        .workspaces
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .map(|workspace| workspace.id.clone())
        .collect();
    let live_features: HashSet<String> = state
        .features
        .lock()
        .map_err(|_| "estado bloqueado")?
        .iter()
        .map(|feature| feature.id.clone())
        .collect();

    let Ok(entries) = fs::read_dir(context::contexts_root(&state.data_dir)) else {
        return Ok(0);
    };
    let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
    let mut hydrated = 0;
    for entry in entries.flatten() {
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let hash = entry.file_name().to_string_lossy().to_string();
        if hash.is_empty() || servers.contains_key(&hash) {
            continue;
        }
        let Some(meta) = context::read_meta(&entry.path()) else {
            continue;
        };
        let mut workspaces = Vec::new();
        let mut features = Vec::new();
        for owner in meta.workspaces {
            if live_workspaces.contains(&owner) {
                workspaces.push(owner);
            } else if live_features.contains(&owner) {
                features.push(owner);
            }
        }
        if workspaces.is_empty() && features.is_empty() {
            continue;
        }
        servers.insert(
            hash.clone(),
            ServerHandle::suspended(
                &hash,
                workspaces,
                features,
                meta.suspended_at.or(Some(server::now_ms())),
                meta.last_resume_ms,
                meta.last_freed_bytes,
            ),
        );
        hydrated += 1;
    }
    Ok(hydrated)
}

/// Estado runtime de todas las huellas, incluidas las suspendidas y las que
/// están arrancando. Un proceso muerto se degrada a suspendido.
pub fn runtime_status(state: &AppState) -> Result<Vec<ContextRuntimeInfo>, String> {
    let now = server::now_ms();
    let mut degraded = Vec::new();
    let mut result = Vec::new();
    {
        let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
        for (hash, handle) in servers.iter_mut() {
            if handle.state == ContextProcessState::Active && !server::is_alive(handle) {
                handle.take_child();
                handle.mark_suspended(now, handle.last_freed_bytes);
                degraded.push(hash.clone());
            }
            let state = match handle.state {
                ContextProcessState::Active => ContextRuntimeState::Active,
                ContextProcessState::Starting => ContextRuntimeState::Starting,
                ContextProcessState::Suspended => ContextRuntimeState::Suspended,
            };
            result.push(ContextRuntimeInfo {
                context_hash: hash.clone(),
                state,
                workspaces: handle.workspaces.clone(),
                features: handle.features.clone(),
                base_url: (state == ContextRuntimeState::Active)
                    .then(|| format!("http://127.0.0.1:{}", handle.port)),
                last_activity_at: handle.last_activity_at,
                suspended_at: handle.suspended_at,
                last_resume_ms: handle.last_resume_ms,
                last_freed_bytes: handle.last_freed_bytes,
            });
        }
    }
    for hash in degraded {
        let _ = context::mark_suspended(&state.data_dir, &hash, now, None);
    }
    result.sort_by(|a, b| a.context_hash.cmp(&b.context_hash));
    Ok(result)
}

/// Alta, renovación o baja de un lease de actividad de la UI.
pub async fn set_lease(
    state: &AppState,
    context_hash: &str,
    lease_id: &str,
    reason: &str,
    active: bool,
) -> Result<(), String> {
    if context_hash.is_empty() || lease_id.is_empty() {
        return Err("El lease necesita contexto e id".into());
    }
    // Serializa con la suspensión: un lease no puede entrar justo después de
    // decidir suspender y antes de parar el proceso.
    let _guard = state.lifecycle.lock().await;
    let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
    if let Some(handle) = servers.get_mut(context_hash) {
        handle.set_lease(lease_id, reason, active);
    }
    Ok(())
}

/// Una pasada del temporizador. Devuelve las huellas suspendidas.
pub async fn run_tick(state: &AppState) -> Vec<String> {
    let (enabled, minutes) = state
        .settings
        .lock()
        .map(|settings| {
            (
                settings.suspend_inactive_contexts,
                settings.context_idle_minutes,
            )
        })
        .unwrap_or((false, 30));
    if !enabled {
        return Vec::new();
    }
    let timeout_ms = u64::from(minutes.max(1)) * 60_000;
    let now = server::now_ms();

    let candidates: Vec<String> = {
        let Ok(mut servers) = state.servers.lock() else {
            return Vec::new();
        };
        let mut candidates = Vec::new();
        for (hash, handle) in servers.iter_mut() {
            if handle.state != ContextProcessState::Active
                || !server::is_alive(handle)
                || handle.is_empty()
            {
                continue;
            }
            let leases = handle.prune_leases(now, LEASE_TTL_MS);
            if leases > 0 {
                handle.last_activity_at = now;
                continue;
            }
            if should_suspend(
                enabled,
                now,
                handle.last_activity_at,
                timeout_ms,
                leases,
                &ActivitySignal::default(),
            ) {
                candidates.push(hash.clone());
            }
        }
        candidates
    };

    let mut suspended = Vec::new();
    for hash in candidates {
        if suspend_if_idle(state, &hash, timeout_ms).await {
            suspended.push(hash);
        }
    }
    suspended
}

/// Extrae el proceso y deja el handle suspendido conservando sus dueños.
/// La RAM se mide antes de que el hijo desaparezca.
pub fn take_for_suspension(
    handle: &mut ServerHandle,
) -> (Option<tokio::process::Child>, Option<u64>) {
    let pid = handle.child.as_ref().and_then(|child| child.id());
    let freed = pid.and_then(resources::process_memory_bytes);
    let child = handle.take_child();
    handle.mark_suspended(server::now_ms(), freed);
    (child, freed)
}

async fn suspend_if_idle(state: &AppState, hash: &str, timeout_ms: u64) -> bool {
    let _guard = state.lifecycle.lock().await;

    let (port, password) = {
        let Ok(mut servers) = state.servers.lock() else {
            return false;
        };
        let Some(handle) = servers.get_mut(hash) else {
            return false;
        };
        if handle.state != ContextProcessState::Active
            || !server::is_alive(handle)
            || handle.is_empty()
        {
            return false;
        }
        let now = server::now_ms();
        let leases = handle.prune_leases(now, LEASE_TTL_MS);
        if leases > 0 {
            handle.last_activity_at = now;
            return false;
        }
        if !should_suspend(
            true,
            now,
            handle.last_activity_at,
            timeout_ms,
            leases,
            &ActivitySignal::default(),
        ) {
            return false;
        }
        (handle.port, handle.password.clone())
    };

    let signal = match probe(port, &password).await {
        Ok(signal) => signal,
        Err(_) => return false,
    };
    if signal.is_busy() {
        if let Ok(mut servers) = state.servers.lock()
            && let Some(handle) = servers.get_mut(hash)
        {
            handle.last_activity_at = server::now_ms();
        }
        return false;
    }

    let (child, freed, suspended_at) = {
        let Ok(mut servers) = state.servers.lock() else {
            return false;
        };
        let Some(handle) = servers.get_mut(hash) else {
            return false;
        };
        let now = server::now_ms();
        if handle.state != ContextProcessState::Active
            || handle.is_empty()
            || handle.prune_leases(now, LEASE_TTL_MS) > 0
        {
            return false;
        }
        let (child, freed) = take_for_suspension(handle);
        (child, freed, now)
    };

    if let Some(mut child) = child {
        server::stop_child(&mut child).await;
    }
    let _ = context::mark_suspended(&state.data_dir, hash, suspended_at, freed);
    true
}

async fn probe(port: u16, password: &str) -> Result<ActivitySignal, String> {
    let client = reqwest::Client::builder()
        .timeout(PROBE_TIMEOUT)
        .build()
        .map_err(|error| format!("cliente de sonda: {error}"))?;
    let base = format!("http://127.0.0.1:{port}");
    let (sessions, permissions, forms, terminals) = tokio::join!(
        get_json(&client, &base, password, "/api/session/active"),
        get_json(&client, &base, password, "/api/permission/request"),
        get_json(&client, &base, password, "/api/form"),
        get_json(&client, &base, password, "/api/pty"),
    );
    Ok(ActivitySignal {
        running_sessions: count_map(&sessions?),
        pending_permissions: count_data(&permissions?),
        pending_forms: count_data(&forms?),
        terminals: count_data(&terminals?),
    })
}

async fn get_json(
    client: &reqwest::Client,
    base: &str,
    password: &str,
    path: &str,
) -> Result<serde_json::Value, String> {
    let response = client
        .get(format!("{base}{path}"))
        .basic_auth("opencode", Some(password))
        .send()
        .await
        .map_err(|error| format!("GET {path}: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("GET {path}: {}", response.status()));
    }
    response
        .json::<serde_json::Value>()
        .await
        .map_err(|error| format!("GET {path}: {error}"))
}

fn count_map(value: &serde_json::Value) -> usize {
    if let Some(data) = value.get("data") {
        if let Some(items) = data.as_object() {
            return items.len();
        }
        if let Some(items) = data.as_array() {
            return items.len();
        }
    }
    value.as_object().map(|items| items.len()).unwrap_or(0)
}

fn count_data(value: &serde_json::Value) -> usize {
    value
        .get("data")
        .and_then(|data| data.as_array())
        .map(|items| items.len())
        .or_else(|| value.as_array().map(|items| items.len()))
        .unwrap_or(0)
}

/// Bucle del supervisor. Se lanza una vez al arrancar la app.
pub async fn supervise(app: tauri::AppHandle) {
    loop {
        tokio::time::sleep(Duration::from_millis(TICK_MS)).await;
        let Some(state) = app.try_state::<AppState>() else {
            break;
        };
        let _ = run_tick(&state).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AppSettings;
    use std::path::PathBuf;

    fn temp_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "opentemplates-lifecycle-{label}-{}",
            uuid::Uuid::new_v4().simple()
        ))
    }

    fn write_context(data_dir: &std::path::Path, hash: &str, owners: &[&str]) {
        let dir = context::ensure(data_dir, hash, "/repo").unwrap();
        let mut meta = context::read_meta(&dir).unwrap();
        meta.workspaces = owners.iter().map(|owner| owner.to_string()).collect();
        meta.suspended_at = Some(11);
        meta.last_resume_ms = Some(22);
        meta.last_freed_bytes = Some(333);
        let raw = serde_json::to_string_pretty(&meta).unwrap();
        fs::write(dir.join("context.json"), raw).unwrap();
    }

    #[test]
    fn no_suspende_con_la_opcion_desactivada() {
        let signal = ActivitySignal::default();
        assert!(!should_suspend(false, 100, 0, 1, 0, &signal));
        assert!(should_suspend(true, 100, 0, 100, 0, &signal));
    }

    #[test]
    fn respeta_el_timeout_configurado() {
        let signal = ActivitySignal::default();
        assert!(!should_suspend(true, 99, 0, 100, 0, &signal));
        assert!(should_suspend(true, 100, 0, 100, 0, &signal));
    }

    #[test]
    fn cada_consumidor_bloquea_la_suspension() {
        for signal in [
            ActivitySignal {
                running_sessions: 1,
                ..ActivitySignal::default()
            },
            ActivitySignal {
                pending_permissions: 1,
                ..ActivitySignal::default()
            },
            ActivitySignal {
                pending_forms: 1,
                ..ActivitySignal::default()
            },
            ActivitySignal {
                terminals: 1,
                ..ActivitySignal::default()
            },
        ] {
            assert!(signal.is_busy());
            assert!(!should_suspend(true, 100, 0, 100, 0, &signal));
        }
        assert!(!ActivitySignal::default().is_busy());
    }

    #[test]
    fn los_leases_vivos_bloquean_y_los_caducados_se_podan() {
        let mut handle = ServerHandle::suspended("h", vec!["w1".into()], vec![], None, None, None);
        handle.set_lease("view:w1", "view", true);
        let now = server::now_ms();
        assert_eq!(handle.prune_leases(now, LEASE_TTL_MS), 1);
        assert_eq!(handle.prune_leases(now + LEASE_TTL_MS + 1, LEASE_TTL_MS), 0);
        handle.set_lease("view:w1", "view", false);
        assert!(handle.leases.is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn suspender_conserva_duennos_y_termina_el_proceso() {
        let mut handle = ServerHandle::suspended(
            "h",
            vec!["w1".into(), "w2".into()],
            vec!["f1".into()],
            None,
            None,
            None,
        );
        handle.state = ContextProcessState::Active;
        handle.child = Some(
            tokio::process::Command::new("sleep")
                .arg("60")
                .spawn()
                .unwrap(),
        );
        let (mut child, _freed) = take_for_suspension(&mut handle);
        assert_eq!(handle.state, ContextProcessState::Suspended);
        assert!(handle.suspended_at.is_some());
        assert_eq!(handle.workspaces, vec!["w1".to_string(), "w2".to_string()]);
        assert_eq!(handle.features, vec!["f1".to_string()]);
        assert!(handle.child.is_none());
        let mut child = child.take().unwrap();
        server::stop_child(&mut child).await;
    }

    #[test]
    fn reanudar_limpia_la_suspension_y_conserva_duennos() {
        let data_dir = temp_root("reanuda");
        let dir = context::ensure(&data_dir, "hash", "/repo").unwrap();
        context::attach(&data_dir, "hash", "/repo", "w1").unwrap();
        context::mark_suspended(&data_dir, "hash", 123, Some(456)).unwrap();
        let meta = context::read_meta(&dir).unwrap();
        assert_eq!(meta.suspended_at, Some(123));
        assert_eq!(meta.last_freed_bytes, Some(456));

        context::mark_resumed(&data_dir, "hash", 789).unwrap();
        let meta = context::read_meta(&dir).unwrap();
        assert_eq!(meta.suspended_at, None);
        assert_eq!(meta.last_resume_ms, Some(789));
        assert_eq!(meta.workspaces, vec!["w1".to_string()]);

        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn la_sonda_interpreta_las_respuestas_reales() {
        let empty: serde_json::Value = serde_json::json!({ "data": {} });
        assert_eq!(count_map(&empty), 0);
        let running: serde_json::Value =
            serde_json::json!({ "data": { "s1": { "type": "running" } } });
        assert_eq!(count_map(&running), 1);
        let permissions: serde_json::Value = serde_json::json!({
            "location": { "directory": "/repo" },
            "data": [{"id": "p1"}]
        });
        assert_eq!(count_data(&permissions), 1);
        let no_forms: serde_json::Value = serde_json::json!({
            "location": { "directory": "/repo" },
            "data": []
        });
        assert_eq!(count_data(&no_forms), 0);
    }

    #[test]
    fn plan_start_distingue_activo_arrancando_y_suspendido() {
        let active = ServerHandle::suspended("h", vec!["w1".into()], vec![], None, None, None);
        let mut active = active;
        active.state = ContextProcessState::Active;
        assert_eq!(plan_start(Some(&active)), StartPlan::Reuse);

        let starting = ServerHandle::starting("h");
        assert_eq!(plan_start(Some(&starting)), StartPlan::Wait);

        let suspended =
            ServerHandle::suspended("h", vec!["w1".into()], vec!["f1".into()], None, None, None);
        assert_eq!(
            plan_start(Some(&suspended)),
            StartPlan::Resume {
                workspaces: vec!["w1".into()],
                features: vec!["f1".into()],
            }
        );
        assert_eq!(plan_start(None), StartPlan::Spawn);
    }

    #[test]
    fn hidrata_suspendidos_solo_con_duennos_vivos() {
        let data_dir = temp_root("hidrata");
        write_context(&data_dir, "vivo", &["w1", "fantasma"]);
        write_context(&data_dir, "sin-dueno", &["fantasma"]);

        let state = AppState::load(data_dir.clone());
        {
            let mut workspaces = state.workspaces.lock().unwrap();
            workspaces.push(crate::model::Workspace {
                id: "w1".into(),
                name: "Uno".into(),
                project_path: "/repo".into(),
                ..crate::model::Workspace::default()
            });
        }
        let hydrated = hydrate_suspended(&state).unwrap();
        assert_eq!(hydrated, 1);
        let servers = state.servers.lock().unwrap();
        let handle = servers.get("vivo").unwrap();
        assert_eq!(handle.state, ContextProcessState::Suspended);
        assert_eq!(handle.workspaces, vec!["w1".to_string()]);
        assert!(!servers.contains_key("sin-dueno"));

        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn el_runtime_status_expone_las_tres_fases() {
        let data_dir = temp_root("runtime");
        let state = AppState::load(data_dir.clone());
        {
            let mut servers = state.servers.lock().unwrap();
            let mut active =
                ServerHandle::suspended("activo", vec!["w1".into()], vec![], None, None, None);
            active.state = ContextProcessState::Active;
            servers.insert("activo".into(), active);
            servers.insert("arrancando".into(), ServerHandle::starting("arrancando"));
            servers.insert(
                "suspendido".into(),
                ServerHandle::suspended("suspendido", vec!["w2".into()], vec![], None, None, None),
            );
        }
        let mut status = runtime_status(&state).unwrap();
        status.sort_by(|a, b| a.context_hash.cmp(&b.context_hash));
        let states: Vec<_> = status.iter().map(|item| item.state).collect();
        assert!(states.contains(&ContextRuntimeState::Suspended));
        assert!(states.contains(&ContextRuntimeState::Starting));

        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn los_ajustes_por_defecto_activan_la_suspension() {
        let settings = AppSettings::default();
        assert!(settings.suspend_inactive_contexts);
        assert_eq!(settings.context_idle_minutes, 30);
    }

    #[cfg(unix)]
    #[tokio::test]
    #[ignore = "requiere opencode real en PATH"]
    async fn suspende_y_reanuda_con_opencode_real() {
        let data_dir = temp_root("real");
        let project = data_dir.join("project");
        let xdg = data_dir.join("xdg/opencode");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&xdg).unwrap();
        fs::write(
            xdg.join("opencode.json"),
            r#"{"$schema":"https://opencode.ai/config.json"}"#,
        )
        .unwrap();

        let state = AppState::load(data_dir.clone());
        let workspace = crate::model::Workspace {
            id: "w-real".into(),
            name: "real".into(),
            project_path: project.to_string_lossy().to_string(),
            ..crate::model::Workspace::default()
        };
        state.workspaces.lock().unwrap().push(workspace.clone());
        let root = project.to_string_lossy().to_string();
        let dir = context::ensure(&data_dir, "hash-real", &root).unwrap();
        context::attach(&data_dir, "hash-real", &root, "w-real").unwrap();

        let first = crate::runner::ensure_server(
            &state,
            &workspace,
            "hash-real",
            &dir,
            crate::runner::Owner::Workspace("w-real".into()),
        )
        .await
        .unwrap();
        assert!(first.pid > 0);

        let mut child = {
            let mut servers = state.servers.lock().unwrap();
            let handle = servers.get_mut("hash-real").unwrap();
            take_for_suspension(handle).0
        };
        if let Some(child) = child.as_mut() {
            server::stop_child(child).await;
        }
        assert_eq!(
            state.servers.lock().unwrap()["hash-real"].state,
            ContextProcessState::Suspended
        );

        let second = crate::runner::ensure_server(
            &state,
            &workspace,
            "hash-real",
            &dir,
            crate::runner::Owner::Workspace("w-real".into()),
        )
        .await
        .unwrap();
        assert!(second.pid > 0);
        assert_eq!(state.servers.lock().unwrap().len(), 1);

        let remaining = { state.servers.lock().unwrap().remove("hash-real") };
        if let Some(handle) = remaining {
            server::stop(handle).await;
        }
        let _ = fs::remove_dir_all(&data_dir);
    }
}
