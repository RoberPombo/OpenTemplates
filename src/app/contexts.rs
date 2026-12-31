//! Contextos de opencode desde la UI: estado runtime, candidatos de borrado y
//! limpieza manual con confirmación en Slint.
//!
//! La vista previa no toca nada; el borrado delega en `commands::lifecycle`
//! para revalidar referencias y servidores vivos justo antes de borrar.

use crate::core::commands::lifecycle;
use crate::core::context_gc::{ContextCandidate, ContextGcOutcome};
use crate::core::model::{ContextRuntimeInfo, ContextRuntimeState};
use crate::core::state::AppState;
use crate::{ContextCandidateItem, ContextRuntimeItem};

#[derive(Debug, Clone)]
pub struct ContextsSnapshot {
    pub runtime: Vec<ContextRuntimeInfo>,
    pub candidates: Vec<ContextCandidate>,
}

impl ContextsSnapshot {
    pub fn runtime_items(&self) -> Vec<ContextRuntimeItem> {
        self.runtime.iter().map(runtime_item).collect()
    }

    pub fn candidate_items(&self) -> Vec<ContextCandidateItem> {
        self.candidates.iter().map(candidate_item).collect()
    }
}

/// Lee el estado runtime y los candidatos sin modificar nada en disco.
pub fn refresh_contexts(state: &AppState) -> Result<ContextsSnapshot, String> {
    let runtime = lifecycle::context_runtime_status(state)?;
    let candidates = lifecycle::context_candidates(state)?;
    Ok(ContextsSnapshot {
        runtime,
        candidates,
    })
}

pub fn runtime_state_label(state: ContextRuntimeState) -> &'static str {
    match state {
        ContextRuntimeState::Active => "activo",
        ContextRuntimeState::Starting => "arrancando",
        ContextRuntimeState::Suspended => "suspendido",
    }
}

fn short_hash(hash: &str) -> String {
    hash.chars().take(16).collect()
}

/// Tamaño legible con unidades binarias; sin decimales por debajo de 10.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".into();
    }
    let mut exponent = 0usize;
    let mut value = bytes as f64;
    while value >= 1024.0 && exponent + 1 < UNITS.len() {
        value /= 1024.0;
        exponent += 1;
    }
    let digits = if exponent == 0 || value >= 10.0 { 0 } else { 1 };
    format!("{value:.digits$} {}", UNITS[exponent])
}

pub fn runtime_item(info: &ContextRuntimeInfo) -> ContextRuntimeItem {
    let mut detail = if info.workspaces.is_empty() {
        "sin workspaces".to_string()
    } else {
        format!("workspaces: {}", info.workspaces.join(", "))
    };
    if !info.features.is_empty() {
        detail.push_str(&format!(" · features: {}", info.features.join(", ")));
    }
    if let Some(url) = info.base_url.as_deref() {
        detail.push_str(&format!(" · {url}"));
    }
    if let Some(freed) = info.last_freed_bytes.filter(|bytes| *bytes > 0) {
        detail.push_str(&format!(" · liberó {}", format_bytes(freed)));
    }
    if let Some(resume) = info.last_resume_ms {
        detail.push_str(&format!(" · reanudación {resume} ms"));
    }
    ContextRuntimeItem {
        hash: info.context_hash.as_str().into(),
        title: format!(
            "{} · {}",
            short_hash(&info.context_hash),
            runtime_state_label(info.state)
        )
        .into(),
        detail: detail.into(),
    }
}

pub fn candidate_item(candidate: &ContextCandidate) -> ContextCandidateItem {
    let root = candidate
        .root
        .as_deref()
        .map(str::trim)
        .filter(|root| !root.is_empty())
        .unwrap_or("raíz desconocida");
    let mut detail = format_bytes(candidate.size_bytes);
    if !candidate.stale_workspaces.is_empty() {
        detail.push_str(&format!(
            " · workspaces inexistentes: {}",
            candidate.stale_workspaces.join(", ")
        ));
    }
    ContextCandidateItem {
        hash: candidate.hash.as_str().into(),
        title: format!("{} · {}", short_hash(&candidate.hash), root).into(),
        detail: detail.into(),
        size: format_bytes(candidate.size_bytes).into(),
    }
}

/// Resumen legible del resultado del borrado: liberados, skips y errores.
pub fn cleanup_summary(outcome: &ContextGcOutcome) -> String {
    let mut lines = vec![format!(
        "Se liberaron {} en {} contexto(s).",
        format_bytes(outcome.freed_bytes),
        outcome.deleted.len()
    )];
    for skip in &outcome.skipped {
        lines.push(format!("{}: {}", short_hash(&skip.hash), skip.reason));
    }
    for error in &outcome.errors {
        lines.push(format!("{}: {}", short_hash(&error.hash), error.message));
    }
    lines.join("\n")
}

pub fn total_candidate_bytes(candidates: &[ContextCandidate]) -> u64 {
    candidates.iter().map(|candidate| candidate.size_bytes).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::context;
    use crate::core::context_gc::{ContextGcError, ContextGcSkip};
    use crate::core::model::{Workspace, WorkspaceMode};
    use crate::core::server::{self, ServerHandle};
    use crate::core::store;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-contexts-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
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
        fs::write(dir.join("logs").join("server.log"), "hola").unwrap();
        dir
    }

    fn runtime(hash: &str, state: ContextRuntimeState, workspaces: &[&str]) -> ContextRuntimeInfo {
        ContextRuntimeInfo {
            context_hash: hash.into(),
            state,
            workspaces: workspaces.iter().map(|id| id.to_string()).collect(),
            features: Vec::new(),
            base_url: (state == ContextRuntimeState::Active)
                .then(|| "http://127.0.0.1:4096".to_string()),
            last_activity_at: 0,
            suspended_at: None,
            last_resume_ms: None,
            last_freed_bytes: None,
        }
    }

    #[test]
    fn mapea_estados_runtime_y_tamanos() {
        let active = runtime_item(&runtime(
            "hash-muy-largo-que-se-recorta",
            ContextRuntimeState::Active,
            &["w1", "w2"],
        ));
        assert_eq!(active.title.as_str(), "hash-muy-largo-q · activo");
        assert_eq!(
            active.detail.as_str(),
            "workspaces: w1, w2 · http://127.0.0.1:4096"
        );
        assert_eq!(active.hash.as_str(), "hash-muy-largo-que-se-recorta");

        let starting = runtime_item(&runtime(
            "hash-start",
            ContextRuntimeState::Starting,
            &[],
        ));
        assert_eq!(starting.title.as_str(), "hash-start · arrancando");
        assert_eq!(starting.detail.as_str(), "sin workspaces");

        let suspended = runtime_item(&runtime(
            "hash-susp",
            ContextRuntimeState::Suspended,
            &["w1"],
        ));
        assert_eq!(suspended.title.as_str(), "hash-susp · suspendido");

        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 kB");
        assert_eq!(format_bytes(10 * 1024), "10 kB");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
    }

    #[test]
    fn mapea_candidatos_con_tamano_raiz_y_workspaces_inexistentes() {
        let candidate = ContextCandidate {
            hash: "hash-huerfano-muy-largo".into(),
            root: Some("/repo-viejo".into()),
            size_bytes: 2048,
            updated_at: 2,
            stale_workspaces: vec!["w-borrado".into()],
        };
        let item = candidate_item(&candidate);
        assert_eq!(item.hash.as_str(), "hash-huerfano-muy-largo");
        assert_eq!(item.title.as_str(), "hash-huerfano-mu · /repo-viejo");
        assert_eq!(item.size.as_str(), "2.0 kB");
        assert_eq!(
            item.detail.as_str(),
            "2.0 kB · workspaces inexistentes: w-borrado"
        );

        let no_root = ContextCandidate {
            root: None,
            stale_workspaces: Vec::new(),
            ..candidate
        };
        let item = candidate_item(&no_root);
        assert_eq!(item.title.as_str(), "hash-huerfano-mu · raíz desconocida");
        assert_eq!(item.detail.as_str(), "2.0 kB");
    }

    #[test]
    fn resume_resultado_con_borrados_skips_y_errores() {
        let outcome = ContextGcOutcome {
            deleted: vec!["hash-borrado".into()],
            skipped: vec![ContextGcSkip {
                hash: "hash-bloqueado".into(),
                reason: "servidor activo".into(),
            }],
            errors: vec![ContextGcError {
                hash: "hash-error".into(),
                message: "permiso denegado".into(),
            }],
            freed_bytes: 4096,
        };
        let summary = cleanup_summary(&outcome);
        assert!(summary.contains("Se liberaron 4.0 kB en 1 contexto(s)."), "{summary}");
        assert!(summary.contains("hash-bloqueado: servidor activo"), "{summary}");
        assert!(summary.contains("hash-error: permiso denegado"), "{summary}");
    }

    #[test]
    fn refresca_contextos_runtime_y_candidatos_con_data_dir_temporal() {
        let root = temp_root("refresco");
        let data_dir = root.join("data");
        store::save_workspaces(
            &data_dir,
            &[Workspace {
                id: "w1".into(),
                name: "Activo".into(),
                project_path: "/repo".into(),
                mode: WorkspaceMode::Adhoc,
                context_hash: Some("hash-activo".into()),
                ..Workspace::default()
            }],
        )
        .unwrap();
        let state = AppState::load(data_dir.clone());
        let orphan = write_context(&data_dir, "hash-huerfano", "/repo-viejo", &["w-viejo"]);
        write_context(&data_dir, "hash-activo", "/repo", &["w1"]);
        {
            let mut servers = state.servers.lock().unwrap();
            servers.insert(
                "hash-activo".into(),
                ServerHandle::starting("hash-activo"),
            );
        }

        let snapshot = refresh_contexts(&state).unwrap();
        let runtime_items = snapshot.runtime_items();
        assert_eq!(runtime_items.len(), 1);
        assert_eq!(runtime_items[0].hash.as_str(), "hash-activo");
        assert_eq!(runtime_items[0].title.as_str(), "hash-activo · arrancando");

        let candidates = snapshot.candidate_items();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].hash.as_str(), "hash-huerfano");
        assert_eq!(
            total_candidate_bytes(&snapshot.candidates),
            snapshot.candidates[0].size_bytes
        );
        assert!(snapshot.candidates[0].size_bytes >= 4096);
        assert!(orphan.exists());

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn bloquea_contextos_referenciados_y_con_servidor_activo() {
        let root = temp_root("bloqueados");
        let data_dir = root.join("data");
        store::save_workspaces(
            &data_dir,
            &[Workspace {
                id: "w1".into(),
                name: "Asociado".into(),
                project_path: "/repo".into(),
                mode: WorkspaceMode::Adhoc,
                context_hash: Some("hash-referenciado".into()),
                ..Workspace::default()
            }],
        )
        .unwrap();
        let state = AppState::load(data_dir.clone());
        let referenced = write_context(&data_dir, "hash-referenciado", "/repo", &["w1"]);
        let blocked_by_server = write_context(&data_dir, "hash-servidor", "/repo-server", &[]);
        {
            let mut servers = state.servers.lock().unwrap();
            servers.insert(
                "hash-servidor".into(),
                ServerHandle::starting("hash-servidor"),
            );
        }

        // Ninguno es candidato mientras siga referenciado o con servidor vivo.
        let snapshot = refresh_contexts(&state).unwrap();
        assert!(snapshot.candidates.is_empty());

        let outcome = lifecycle::delete_contexts(
            &state,
            vec!["hash-referenciado".into(), "hash-servidor".into()],
        )
        .await
        .unwrap();
        assert!(outcome.deleted.is_empty());
        assert_eq!(outcome.skipped.len(), 2);
        assert!(
            outcome
                .skipped
                .iter()
                .any(|skip| skip.hash == "hash-referenciado"
                    && skip.reason.contains("asociado")),
            "{:?}",
            outcome.skipped
        );
        assert!(
            outcome
                .skipped
                .iter()
                .any(|skip| skip.hash == "hash-servidor"
                    && skip.reason.contains("servidor activo")),
            "{:?}",
            outcome.skipped
        );
        assert!(referenced.exists());
        assert!(blocked_by_server.exists());
        let summary = cleanup_summary(&outcome);
        assert!(summary.contains("en 0 contexto(s)"), "{summary}");
        assert!(summary.contains("hash-servidor: "), "{summary}");

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn borra_candidato_huerfano_y_refresca_lista_y_resumen() {
        let root = temp_root("borrado");
        let data_dir = root.join("data");
        let state = AppState::load(data_dir.clone());
        let orphan = write_context(&data_dir, "hash-huerfano", "/repo-viejo", &["w-viejo"]);

        let before = refresh_contexts(&state).unwrap();
        assert_eq!(before.candidates.len(), 1);
        assert_eq!(before.candidates[0].hash, "hash-huerfano");

        let outcome =
            lifecycle::delete_contexts(&state, vec!["hash-huerfano".into()])
                .await
                .unwrap();
        assert_eq!(outcome.deleted, vec!["hash-huerfano"]);
        assert!(outcome.skipped.is_empty());
        assert!(outcome.errors.is_empty());
        assert!(outcome.freed_bytes > 0);
        assert!(!orphan.exists());

        let after = refresh_contexts(&state).unwrap();
        assert!(after.candidates.is_empty());
        let summary = cleanup_summary(&outcome);
        assert!(summary.contains("en 1 contexto(s)"), "{summary}");

        // Repetir el borrado del mismo hash no revienta: ahora está omitido.
        let repeated =
            lifecycle::delete_contexts(&state, vec!["hash-huerfano".into()])
                .await
                .unwrap();
        assert!(repeated.deleted.is_empty());
        assert_eq!(repeated.skipped.len(), 1);
        assert!(repeated.skipped[0].reason.contains("ya no existe"));

        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
