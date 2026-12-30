//! Motor compartido de contextos y servidores opencode.
//!
//! Un contexto se materializa a partir de un `Workspace` (real o sintético) y
//! una raíz estable. El servidor se reutiliza por huella y admite varios dueños:
//! workspaces y features. Así el coordinador no necesita un workspace propio ni
//! aparece en las listas de workspaces.
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::core::config;
use crate::core::context;
use crate::core::model::{ServerInfo, Workspace};
use crate::core::server::{self, ContextProcessState, ServerHandle};
use crate::core::state::AppState;

/// Dueño de un contexto/servidor arrancado.
#[derive(Debug, Clone)]
pub enum Owner {
    Workspace(String),
    Feature(String),
}

impl Owner {
    pub fn id(&self) -> &str {
        match self {
            Owner::Workspace(id) | Owner::Feature(id) => id,
        }
    }

    fn is_feature(&self) -> bool {
        matches!(self, Owner::Feature(_))
    }

    fn attach(&self, handle: &mut ServerHandle) {
        let list = if self.is_feature() {
            &mut handle.features
        } else {
            &mut handle.workspaces
        };
        if !list.iter().any(|id| id == self.id()) {
            list.push(self.id().to_string());
        }
    }

    /// Quita el dueño; devuelve `true` si el servidor se queda sin dueños.
    fn detach(&self, handle: &mut ServerHandle) -> bool {
        if self.is_feature() {
            handle.features.retain(|id| id != self.id());
        } else {
            handle.workspaces.retain(|id| id != self.id());
        }
        handle.features.is_empty() && handle.workspaces.is_empty()
    }
}

pub struct MaterializedContext {
    pub hash: String,
    pub dir: PathBuf,
    pub materialized: config::Materialized,
}

pub fn find_opencode_bin() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("OPENCODE_BIN") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(path) = which::which("opencode") {
        return Some(path);
    }
    // El instalador oficial de opencode deja el binario en ~/.opencode/bin.
    let home = dirs::home_dir()?;
    let names: &[&str] = if cfg!(windows) {
        &["opencode.exe", "opencode"]
    } else {
        &["opencode"]
    };
    for dir in [".opencode/bin", ".local/bin"] {
        for name in names {
            let path = home.join(dir).join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

pub fn bin_error() -> String {
    "No se encontró el binario de opencode. Instálalo en el PATH o en ~/.opencode/bin, o define OPENCODE_BIN."
        .into()
}

/// Materializa la config de un `Workspace` en su contexto y devuelve la huella.
pub fn materialize(
    data_dir: &Path,
    workspace: &Workspace,
    workspace_dir: &Path,
    root: &str,
) -> Result<MaterializedContext, String> {
    let (global, error) = config::read_global_config();
    let global_dir = config::global_config_dir();
    let plan = config::plan(workspace, workspace_dir, &global_dir, &global);
    let hash = context::fingerprint_without_model(root, &plan.config, &plan.agents_md);
    let dir = context::ensure(data_dir, &hash, root)?;
    let mut materialized = config::write_plan(workspace, workspace_dir, &dir, &plan)?;
    if let Some(error) = error {
        materialized.warnings.push(error);
    }
    Ok(MaterializedContext {
        hash,
        dir,
        materialized,
    })
}

pub fn info_for(owner: &Owner, handle: &mut ServerHandle) -> Option<ServerInfo> {
    if !server::is_alive(handle) {
        return None;
    }
    Some(ServerInfo {
        workspace_id: owner.id().to_string(),
        context_hash: handle.context_hash.clone(),
        base_url: format!("http://127.0.0.1:{}", handle.port),
        password: handle.password.clone(),
        port: handle.port,
        pid: handle
            .child
            .as_ref()
            .and_then(|child| child.id())
            .unwrap_or(0),
        model: handle.model.clone(),
        models: handle.models.clone(),
    })
}

/// Arranca, reutiliza o reanuda el servidor del contexto y registra al dueño.
pub async fn ensure_server(
    state: &AppState,
    workspace: &Workspace,
    hash: &str,
    context_dir: &Path,
    owner: Owner,
) -> Result<ServerInfo, String> {
    // Un solo proceso por huella: las transiciones se serializan.
    let _guard = state.lifecycle.lock().await;

    let previous = {
        let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
        match crate::core::context_lifecycle::plan_start(servers.get(hash)) {
            crate::core::context_lifecycle::StartPlan::Reuse => {
                let handle = servers.get_mut(hash).expect("servidor comprobado");
                if server::is_alive(handle) {
                    owner.attach(handle);
                    handle.last_activity_at = server::now_ms();
                    return info_for(&owner, handle)
                        .ok_or_else(|| "El servidor no tiene PID".to_string());
                }
                // El proceso murió sin pasar por la suspensión: se reanuda.
                servers.remove(hash)
            }
            crate::core::context_lifecycle::StartPlan::Wait => {
                return Err("El contexto está arrancando. Espera a que termine.".into());
            }
            crate::core::context_lifecycle::StartPlan::Resume { .. }
            | crate::core::context_lifecycle::StartPlan::Spawn => servers.remove(hash),
        }
    };
    let had_previous = previous.is_some();
    let mut starting = match previous {
        Some(handle) => handle.into_starting(),
        None => ServerHandle::starting(hash),
    };
    owner.attach(&mut starting);
    state
        .servers
        .lock()
        .map_err(|_| "estado bloqueado")?
        .insert(hash.to_string(), starting);

    let started = Instant::now();
    let result = async {
        let bin = find_opencode_bin().ok_or_else(bin_error)?;
        server::spawn(workspace, context_dir, &bin, hash).await
    }
    .await;

    match result {
        Ok((mut spawned, _)) => {
            let elapsed = started.elapsed().as_millis() as u64;
            let placeholder = state
                .servers
                .lock()
                .map_err(|_| "estado bloqueado")?
                .remove(hash)
                .ok_or_else(|| "El contexto desapareció durante el arranque".to_string())?;
            for id in placeholder.workspaces {
                if !spawned.workspaces.iter().any(|current| current == &id) {
                    spawned.workspaces.push(id);
                }
            }
            for id in placeholder.features {
                if !spawned.features.iter().any(|current| current == &id) {
                    spawned.features.push(id);
                }
            }
            owner.attach(&mut spawned);
            spawned.leases = placeholder.leases;
            if had_previous {
                spawned.last_resume_ms = Some(elapsed);
            }
            spawned.last_activity_at = server::now_ms();
            let info = info_for(&owner, &mut spawned)
                .ok_or_else(|| "El servidor no tiene PID".to_string())?;
            state
                .servers
                .lock()
                .map_err(|_| "estado bloqueado")?
                .insert(hash.to_string(), spawned);
            if had_previous {
                let _ = context::mark_resumed(&state.data_dir, hash, elapsed);
            }
            Ok(info)
        }
        Err(error) => {
            let placeholder = state
                .servers
                .lock()
                .map_err(|_| "estado bloqueado")?
                .remove(hash);
            if had_previous && let Some(mut handle) = placeholder {
                handle.state = ContextProcessState::Suspended;
                handle.suspended_at = Some(server::now_ms());
                handle.port = 0;
                handle.password.clear();
                state
                    .servers
                    .lock()
                    .map_err(|_| "estado bloqueado")?
                    .insert(hash.to_string(), handle);
                let _ = context::mark_suspended(&state.data_dir, hash, server::now_ms(), None);
            }
            Err(error)
        }
    }
}

/// Estado del servidor si el dueño está enganchado a uno vivo. Con `hash`,
/// solo devuelve ese contexto: una feature puede tener varios servidores
/// (coordinador y pasos con perfiles distintos) y el estado debe ser el suyo.
pub fn status_for_owner_hash(
    state: &AppState,
    owner: &Owner,
    hash: Option<&str>,
) -> Option<ServerInfo> {
    let mut servers = state.servers.lock().ok()?;
    for (key, handle) in servers.iter_mut() {
        if let Some(expected) = hash
            && key != expected
        {
            continue;
        }
        let attached = if owner.is_feature() {
            handle.features.iter().any(|id| id == owner.id())
        } else {
            handle.workspaces.iter().any(|id| id == owner.id())
        };
        if attached && server::is_alive(handle) {
            return info_for(owner, handle);
        }
    }
    None
}

/// Suelta al dueño y para el proceso solo si ya no queda nadie usándolo.
pub async fn stop_owner(state: &AppState, owner: Owner) -> Result<(), String> {
    let _guard = state.lifecycle.lock().await;
    let mut stopped = None;
    let mut hashes = Vec::new();
    {
        let mut servers = state.servers.lock().map_err(|_| "estado bloqueado")?;
        let keys: Vec<String> = servers
            .iter()
            .filter(|(_, handle)| {
                if owner.is_feature() {
                    handle.features.iter().any(|id| id == owner.id())
                } else {
                    handle.workspaces.iter().any(|id| id == owner.id())
                }
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            hashes.push(key.clone());
            let mut empty = false;
            if let Some(handle) = servers.get_mut(&key) {
                empty = owner.detach(handle);
            }
            if empty {
                stopped = servers.remove(&key);
            }
        }
    }
    if let Some(handle) = stopped {
        server::stop(handle).await;
    }
    for hash in hashes {
        let _ = context::detach(&state.data_dir, &hash, owner.id());
    }
    Ok(())
}
