//! Recolección manual de contextos de opencode sin uso.
//!
//! Un contexto vive en `<appdata>/contexts/<huella>/` y es candidato solo si ya no
//! lo referencia ningún workspace ni feature, ningún `contextHash` guardado apunta
//! a él y no tiene un servidor vivo. La vista previa no toca nada; el borrado
//! revalida, para un servidor huérfano antes de borrar y se niega ante uno activo.
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::core::context;
use crate::core::server::{self, ServerHandle};

/// Contexto que ya no usa ningún workspace y se puede ofrecer para borrar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextCandidate {
    pub hash: String,
    pub root: Option<String>,
    pub size_bytes: u64,
    pub updated_at: u64,
    /// Ids de `context.json` que ya no existen en `workspaces.json` ni en
    /// `features.json`.
    pub stale_workspaces: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextGcSkip {
    pub hash: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextGcError {
    pub hash: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextGcOutcome {
    pub deleted: Vec<String>,
    pub skipped: Vec<ContextGcSkip>,
    pub errors: Vec<ContextGcError>,
    pub freed_bytes: u64,
}

/// Referencias vivas que protegen un contexto. Los ids de feature también
/// cuentan: el runner las engancha a la misma lista `workspaces` del contexto.
#[derive(Debug, Clone, Default)]
pub struct LiveRefs {
    pub owner_ids: HashSet<String>,
    pub workspace_hashes: HashSet<String>,
}

impl LiveRefs {
    pub fn new(
        owner_ids: impl IntoIterator<Item = String>,
        workspace_hashes: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            owner_ids: owner_ids.into_iter().collect(),
            workspace_hashes: workspace_hashes.into_iter().collect(),
        }
    }

    fn references(&self, hash: &str, meta: Option<&context::ContextMeta>) -> bool {
        if self.workspace_hashes.contains(hash) {
            return true;
        }
        meta.map(|meta| meta.workspaces.iter().any(|id| self.owner_ids.contains(id)))
            .unwrap_or(false)
    }
}

/// Presencia del proceso que sirve la huella.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerPresence {
    /// No hay proceso vivo.
    Absent,
    /// Proceso vivo sin dueños: se puede parar y borrar.
    Orphan,
    /// Proceso vivo con algún dueño enganchado: no se borra.
    Active,
}

/// Qué hacer con un servidor que sigue vivo al borrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeletePlan {
    Delete,
    StopServerThenDelete,
}

pub fn server_presence(handle: &mut ServerHandle) -> ServerPresence {
    if handle.state == server::ContextProcessState::Starting {
        return ServerPresence::Active;
    }
    if handle.state == server::ContextProcessState::Suspended {
        return if handle.is_empty() {
            ServerPresence::Absent
        } else {
            ServerPresence::Active
        };
    }
    if !server::is_alive(handle) {
        return if handle.is_empty() {
            ServerPresence::Absent
        } else {
            // Un proceso muerto con dueños se degrada a suspendido; hasta que
            // el estado lo refleje, no se borra su carpeta.
            ServerPresence::Active
        };
    }
    if handle.is_empty() {
        ServerPresence::Orphan
    } else {
        ServerPresence::Active
    }
}

/// Una huella válida es un único componente normal dentro de `contexts/`.
fn is_safe_hash(hash: &str) -> bool {
    if hash.is_empty() || hash.contains('\\') || hash == "." || hash == ".." {
        return false;
    }
    Path::new(hash).file_name().and_then(|name| name.to_str()) == Some(hash)
}

fn updated_ms(dir: &Path) -> u64 {
    fs::metadata(dir)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// Suma el tamaño de los ficheros regulares sin seguir symlinks.
pub fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0;
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            total += dir_size(&entry.path());
        } else if file_type.is_file() {
            total += entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        }
    }
    total
}

/// Lista los contextos sin referencias vivas ni servidor vivo. Sin efectos.
pub fn collect_candidates(
    data_dir: &Path,
    refs: &LiveRefs,
    live_hashes: &HashSet<String>,
) -> Vec<ContextCandidate> {
    let Ok(entries) = fs::read_dir(context::contexts_root(data_dir)) else {
        return Vec::new();
    };
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let hash = entry.file_name().to_string_lossy().to_string();
        if !is_safe_hash(&hash) || live_hashes.contains(&hash) {
            continue;
        }
        let dir = entry.path();
        let meta = context::read_meta(&dir);
        if refs.references(&hash, meta.as_ref()) {
            continue;
        }
        let stale_workspaces = meta
            .as_ref()
            .map(|meta| meta.workspaces.clone())
            .unwrap_or_default();
        candidates.push(ContextCandidate {
            hash,
            root: meta.as_ref().map(|meta| meta.root.clone()),
            size_bytes: dir_size(&dir),
            updated_at: meta
                .as_ref()
                .map(|meta| meta.updated_at)
                .filter(|value| *value > 0)
                .unwrap_or_else(|| updated_ms(&dir)),
            stale_workspaces,
        });
    }
    candidates.sort_by_key(|candidate| candidate.updated_at);
    candidates
}

/// Comprueba que la huella es segura, existe como carpeta y no está referenciada.
pub fn validate_for_delete(
    data_dir: &Path,
    hash: &str,
    refs: &LiveRefs,
) -> Result<PathBuf, String> {
    if !is_safe_hash(hash) {
        return Err("Huella de contexto inválida".into());
    }
    let dir = context::context_dir(data_dir, hash);
    if !dir.is_dir() {
        return Err("El contexto ya no existe en disco".into());
    }
    let meta = context::read_meta(&dir);
    if refs.references(hash, meta.as_ref()) {
        return Err("El contexto todavía está asociado a un workspace o feature".into());
    }
    Ok(dir)
}

/// Decide si se puede borrar según el servidor vivo. Bloquea el activo y deja
/// parar el huérfano.
pub fn plan_delete(
    data_dir: &Path,
    hash: &str,
    refs: &LiveRefs,
    presence: ServerPresence,
) -> Result<DeletePlan, String> {
    validate_for_delete(data_dir, hash, refs)?;
    match presence {
        ServerPresence::Active => Err(
            "El contexto tiene un servidor activo o está suspendido con dueños y no se puede borrar"
                .into(),
        ),
        ServerPresence::Orphan => Ok(DeletePlan::StopServerThenDelete),
        ServerPresence::Absent => Ok(DeletePlan::Delete),
    }
}

/// Borra la carpeta del contexto y devuelve los bytes liberados.
pub fn remove_context(data_dir: &Path, hash: &str) -> Result<u64, String> {
    if !is_safe_hash(hash) {
        return Err("Huella de contexto inválida".into());
    }
    let dir = context::context_dir(data_dir, hash);
    if !dir.is_dir() {
        return Err("El contexto ya no existe en disco".into());
    }
    let freed = dir_size(&dir);
    fs::remove_dir_all(&dir)
        .map_err(|error| format!("No se pudo borrar {}: {error}", dir.display()))?;
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "opentemplates-context-gc-{label}-{}",
            uuid::Uuid::new_v4().simple()
        ))
    }

    fn write_context(data_dir: &Path, hash: &str, root: &str, workspaces: &[&str]) -> PathBuf {
        let dir = context::ensure(data_dir, hash, root).unwrap();
        let meta = context::ContextMeta {
            version: context::FINGERPRINT_VERSION,
            hash: hash.to_string(),
            root: root.to_string(),
            workspaces: workspaces.iter().map(|id| id.to_string()).collect(),
            created_at: 1,
            updated_at: 2,
            suspended_at: None,
            last_resume_ms: None,
            last_freed_bytes: None,
        };
        fs::write(
            dir.join("context.json"),
            serde_json::to_string_pretty(&meta).unwrap(),
        )
        .unwrap();
        fs::write(dir.join("opencode.db"), vec![0u8; 4096]).unwrap();
        fs::write(dir.join("logs/server.log"), "hola").unwrap();
        dir
    }

    fn handle(child: tokio::process::Child, hash: &str, workspaces: &[&str]) -> ServerHandle {
        let mut handle = ServerHandle::suspended(
            hash,
            workspaces.iter().map(|id| id.to_string()).collect(),
            Vec::new(),
            None,
            None,
            None,
        );
        handle.state = server::ContextProcessState::Active;
        handle.child = Some(child);
        handle
    }

    #[test]
    fn un_contexto_referenciado_no_es_candidato_ni_se_borra() {
        let data_dir = temp_root("referenciado");
        let hash = "hash-referenciado";
        let dir = write_context(&data_dir, hash, "/repo", &["w1"]);
        let refs = LiveRefs::new(["w1".to_string()], std::iter::empty());

        let candidates = collect_candidates(&data_dir, &refs, &HashSet::new());
        assert!(candidates.is_empty());
        let error = validate_for_delete(&data_dir, hash, &refs).unwrap_err();
        assert!(error.contains("asociado"));
        assert!(dir.join("opencode.db").exists());

        // Un workspace guardado con ese contextHash también lo protege, aunque
        // el refcount ya esté vacío.
        let empty_meta = write_context(&data_dir, "hash-guardado", "/repo", &[]);
        let refs = LiveRefs::new(["w1".to_string()], ["hash-guardado".to_string()]);
        assert!(collect_candidates(&data_dir, &refs, &HashSet::new()).is_empty());
        assert!(validate_for_delete(&data_dir, "hash-guardado", &refs).is_err());
        assert!(empty_meta.exists());

        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn un_contexto_huerfano_es_candidato_y_se_borra() {
        let data_dir = temp_root("huerfano");
        let hash = "hash-huerfano";
        let dir = write_context(&data_dir, hash, "/repo-viejo", &["w-borrado"]);
        let refs = LiveRefs::default();

        let candidates = collect_candidates(&data_dir, &refs, &HashSet::new());
        assert_eq!(candidates.len(), 1);
        let candidate = &candidates[0];
        assert_eq!(candidate.hash, hash);
        assert_eq!(candidate.root.as_deref(), Some("/repo-viejo"));
        assert!(candidate.size_bytes >= 4096);
        assert_eq!(candidate.stale_workspaces, vec!["w-borrado"]);
        assert_eq!(candidate.updated_at, 2);

        assert_eq!(
            plan_delete(&data_dir, hash, &refs, ServerPresence::Absent).unwrap(),
            DeletePlan::Delete
        );
        let freed = remove_context(&data_dir, hash).unwrap();
        assert!(freed >= 4096);
        assert!(!dir.exists());
        assert!(collect_candidates(&data_dir, &refs, &HashSet::new()).is_empty());

        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn un_contexto_suspendido_con_duennos_no_es_candidato_ni_se_borra() {
        let data_dir = temp_root("suspendido");
        let hash = "hash-suspendido";
        let dir = write_context(&data_dir, hash, "/repo", &["w1"]);
        let refs = LiveRefs::new(["w1".to_string()], ["hash-suspendido".to_string()]);
        let live: HashSet<String> = std::iter::once(hash.to_string()).collect();

        assert!(collect_candidates(&data_dir, &refs, &live).is_empty());
        let mut handle =
            ServerHandle::suspended(hash, vec!["w1".into()], Vec::new(), Some(1), None, None);
        assert_eq!(server_presence(&mut handle), ServerPresence::Active);
        let error = plan_delete(&data_dir, hash, &refs, ServerPresence::Active).unwrap_err();
        assert!(error.contains("asociado") || error.contains("servidor activo"));
        assert!(dir.exists());

        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn un_suspendido_sin_duennos_no_bloquea_el_gc() {
        let mut handle = ServerHandle::suspended(
            "hash-suspendido",
            Vec::new(),
            Vec::new(),
            Some(1),
            None,
            None,
        );
        assert_eq!(server_presence(&mut handle), ServerPresence::Absent);
    }

    #[test]
    fn una_huella_con_ruta_no_se_toca() {
        let data_dir = temp_root("ruta");
        fs::create_dir_all(&data_dir).unwrap();
        let refs = LiveRefs::default();

        for hash in ["../fuera", "a/b", ".", "..", ""] {
            assert!(
                validate_for_delete(&data_dir, hash, &refs).is_err(),
                "{hash}"
            );
            assert!(remove_context(&data_dir, hash).is_err(), "{hash}");
        }

        let _ = fs::remove_dir_all(&data_dir);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn un_contexto_con_servidor_vivo_esta_bloqueado() {
        let data_dir = temp_root("servidor");
        let hash = "hash-vivo";
        let dir = write_context(&data_dir, hash, "/repo", &[]);
        let refs = LiveRefs::default();

        let child = tokio::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let mut active = handle(child, hash, &["w-activo"]);
        let presence = server_presence(&mut active);
        assert_eq!(presence, ServerPresence::Active);
        let error = plan_delete(&data_dir, hash, &refs, presence).unwrap_err();
        assert!(error.contains("servidor activo"));
        assert!(dir.exists());
        server::stop(active).await;

        let child = tokio::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let mut orphan = handle(child, hash, &[]);
        let presence = server_presence(&mut orphan);
        assert_eq!(presence, ServerPresence::Orphan);
        assert_eq!(
            plan_delete(&data_dir, hash, &refs, presence).unwrap(),
            DeletePlan::StopServerThenDelete
        );
        server::stop(orphan).await;
        assert!(dir.exists(), "planificar no debe borrar todavía");

        // Y sigue siendo borrable después de parar el proceso huérfano.
        let freed = remove_context(&data_dir, hash).unwrap();
        assert!(freed > 0);
        assert!(!dir.exists());

        let _ = fs::remove_dir_all(&data_dir);
    }
}
