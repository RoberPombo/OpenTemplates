use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::oneshot;

use crate::model::{ServerInfo, Workspace};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextProcessState {
    /// Proceso vivo y sirviendo.
    Active,
    /// Proceso en arranque; no hay hijo todavía.
    Starting,
    /// Sin proceso, pero conserva dueños y se puede reanudar.
    Suspended,
}

#[derive(Debug, Clone)]
pub struct ContextLease {
    /// Motivo del lease (`view`, `execution`, `requests`, `terminal`...).
    #[allow(dead_code)]
    pub reason: String,
    pub seen_at: u64,
}

/// Estado en memoria de una huella. Puede tener proceso (`Active`), estar
/// arrancando (`Starting`) o conservar dueños sin proceso (`Suspended`).
pub struct ServerHandle {
    pub port: u16,
    pub password: String,
    pub child: Option<Child>,
    pub state: ContextProcessState,
    /// Huella del contexto que sirve el proceso.
    pub context_hash: String,
    /// Workspaces que tienen este contexto arrancado.
    pub workspaces: Vec<String>,
    /// Features que usan este contexto sin ser workspaces (p. ej. coordinador).
    pub features: Vec<String>,
    pub model: Option<String>,
    pub models: Vec<String>,
    pub last_activity_at: u64,
    pub suspended_at: Option<u64>,
    pub last_resume_ms: Option<u64>,
    pub last_freed_bytes: Option<u64>,
    /// Leases de actividad de la UI, indexados por id de lease.
    pub leases: HashMap<String, ContextLease>,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

impl ServerHandle {
    pub fn starting(context_hash: &str) -> Self {
        Self {
            port: 0,
            password: String::new(),
            child: None,
            state: ContextProcessState::Starting,
            context_hash: context_hash.to_string(),
            workspaces: Vec::new(),
            features: Vec::new(),
            model: None,
            models: Vec::new(),
            last_activity_at: now_ms(),
            suspended_at: None,
            last_resume_ms: None,
            last_freed_bytes: None,
            leases: HashMap::new(),
        }
    }

    pub fn suspended(
        context_hash: &str,
        workspaces: Vec<String>,
        features: Vec<String>,
        suspended_at: Option<u64>,
        last_resume_ms: Option<u64>,
        last_freed_bytes: Option<u64>,
    ) -> Self {
        Self {
            port: 0,
            password: String::new(),
            child: None,
            state: ContextProcessState::Suspended,
            context_hash: context_hash.to_string(),
            workspaces,
            features,
            model: None,
            models: Vec::new(),
            last_activity_at: suspended_at.unwrap_or_else(now_ms),
            suspended_at,
            last_resume_ms,
            last_freed_bytes,
            leases: HashMap::new(),
        }
    }

    /// Reutiliza dueños y métricas del handle anterior para arrancarlo de nuevo.
    pub fn into_starting(mut self) -> Self {
        self.state = ContextProcessState::Starting;
        self.child = None;
        self.port = 0;
        self.password.clear();
        self.last_activity_at = now_ms();
        self
    }

    /// Sin dueños: el proceso se puede parar.
    pub fn is_empty(&self) -> bool {
        self.workspaces.is_empty() && self.features.is_empty()
    }

    pub fn set_lease(&mut self, lease_id: &str, reason: &str, active: bool) {
        let now = now_ms();
        if active {
            self.leases.insert(
                lease_id.to_string(),
                ContextLease {
                    reason: reason.to_string(),
                    seen_at: now,
                },
            );
        } else {
            self.leases.remove(lease_id);
        }
        self.last_activity_at = now;
    }

    /// Elimina leases caducados y devuelve cuántos quedan vivos.
    pub fn prune_leases(&mut self, now: u64, ttl_ms: u64) -> usize {
        self.leases
            .retain(|_, lease| now.saturating_sub(lease.seen_at) <= ttl_ms);
        self.leases.len()
    }

    pub fn take_child(&mut self) -> Option<Child> {
        self.child.take()
    }

    pub fn mark_suspended(&mut self, now: u64, freed_bytes: Option<u64>) {
        self.state = ContextProcessState::Suspended;
        self.suspended_at = Some(now);
        if let Some(bytes) = freed_bytes {
            self.last_freed_bytes = Some(bytes);
        }
        self.port = 0;
        self.password.clear();
        self.leases.clear();
    }
}

fn redact_line(line: &str, password: Option<&str>) -> String {
    if line.to_lowercase().contains("password") {
        return "[password redactada]".to_string();
    }
    if let Some(secret) = password.filter(|value| !value.is_empty())
        && line.contains(secret)
    {
        return line.replace(secret, "[password redactada]");
    }
    line.to_string()
}

fn write_log(path: &Path, line: &str, password: Option<&str>) {
    use std::io::Write;
    let clean = redact_line(line, password);
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if let Ok(mut file) = options.open(path) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));
        }
        let _ = writeln!(file, "{clean}");
    }
}

/// opencode v2 guarda las credenciales en su DB, no en `auth.json`. Cada
/// contexto usa una DB propia (sesiones aisladas), así que hay que copiar ahí
/// las del usuario; `auth import` omite las que ya están.
async fn sync_credentials(bin: &Path, context_dir: &Path) -> Result<(), String> {
    let export = tokio::process::Command::new(bin)
        .args(["auth", "export", "--standalone"])
        .env_remove("OPENCODE_DB")
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|error| format!("auth export no arrancó: {error}"))?;
    if !export.status.success() {
        return Err(format!("auth export falló ({})", export.status));
    }
    if export.stdout.iter().all(u8::is_ascii_whitespace) {
        return Ok(());
    }

    let mut import = tokio::process::Command::new(bin)
        .args(["auth", "import", "--standalone"])
        .env("OPENCODE_DB", context_dir.join("opencode.db"))
        .env("XDG_CONFIG_HOME", context_dir.join("xdg"))
        .env("OPENCODE_DISABLE_PROJECT_CONFIG", "1")
        .env("OPENCODE_DISABLE_AUTOUPDATE", "1")
        .env_remove("OPENCODE_CONFIG")
        .env_remove("OPENCODE_CONFIG_CONTENT")
        .env_remove("OPENCODE_CONFIG_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("auth import no arrancó: {error}"))?;
    if let Some(mut stdin) = import.stdin.take() {
        stdin
            .write_all(&export.stdout)
            .await
            .map_err(|error| format!("no se pudieron enviar las credenciales: {error}"))?;
    }
    let output = import
        .wait_with_output()
        .await
        .map_err(|error| format!("auth import falló: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "auth import falló ({})",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

pub async fn spawn(
    workspace: &Workspace,
    context_dir: &Path,
    bin: &Path,
    context_hash: &str,
) -> Result<(ServerHandle, ServerInfo), String> {
    let log_dir = context_dir.join("logs");
    std::fs::create_dir_all(&log_dir)
        .map_err(|e| format!("No se pudo crear {}: {e}", log_dir.display()))?;
    let log_path = log_dir.join("server.log");

    // Sin credenciales el servidor solo ofrece proveedores sin auth (los
    // gratuitos y los locales), así que los modelos del perfil desaparecen.
    match tokio::time::timeout(Duration::from_secs(20), sync_credentials(bin, context_dir)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => write_log(&log_path, &format!("aviso: credenciales: {error}"), None),
        Err(_) => write_log(
            &log_path,
            "aviso: las credenciales tardaron más de 20 s en sincronizarse",
            None,
        ),
    }

    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| format!("No hay puerto libre: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("No se pudo leer el puerto: {e}"))?
        .port();
    drop(listener);

    let password = uuid::Uuid::new_v4().simple().to_string();

    let mut command = Command::new(bin);
    command
        .arg("serve")
        .arg("--hostname")
        .arg("127.0.0.1")
        .arg("--port")
        .arg(port.to_string())
        .arg("--cors")
        .arg("http://localhost:1420")
        .arg("--cors")
        .arg("http://tauri.localhost")
        .arg("--cors")
        .arg("https://tauri.localhost")
        .arg("--cors")
        .arg("tauri://localhost")
        .current_dir(&workspace.project_path)
        .env("XDG_CONFIG_HOME", context_dir.join("xdg"))
        .env("OPENCODE_DB", context_dir.join("opencode.db"))
        .env("OPENCODE_DISABLE_PROJECT_CONFIG", "1")
        .env("OPENCODE_DISABLE_AUTOUPDATE", "1")
        .env("OPENCODE_SERVER_PASSWORD", &password)
        .env_remove("OPENCODE_CONFIG")
        .env_remove("OPENCODE_CONFIG_CONTENT")
        .env_remove("OPENCODE_CONFIG_DIR")
        .env_remove("OPENCODE_SESSION_ID")
        .env_remove("OPENCODE_PASSWORD")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = command
        .spawn()
        .map_err(|e| format!("No se pudo lanzar opencode ({}): {e}", bin.display()))?;

    let stdout = child.stdout.take().ok_or("Sin stdout de opencode")?;
    let stderr = child.stderr.take().ok_or("Sin stderr de opencode")?;
    let (ready_tx, ready_rx) = oneshot::channel::<()>();

    let stdout_log = log_path.clone();
    let stdout_password = password.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        let mut ready = Some(ready_tx);
        while let Ok(Some(line)) = lines.next_line().await {
            write_log(&stdout_log, &line, Some(&stdout_password));
            if line.contains("server listening")
                && let Some(tx) = ready.take()
            {
                let _ = tx.send(());
            }
        }
    });

    let stderr_log = log_path.clone();
    let stderr_password = password.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            write_log(&stderr_log, &line, Some(&stderr_password));
        }
    });

    tokio::select! {
        _ = ready_rx => {}
        status = child.wait() => {
            return Err(match status {
                Ok(status) => format!("opencode terminó antes de arrancar ({status})"),
                Err(err) => format!("opencode falló antes de arrancar: {err}"),
            });
        }
        _ = tokio::time::sleep(Duration::from_secs(30)) => {
            let _ = child.start_kill();
            return Err("opencode no arrancó en 30 segundos".into());
        }
    }

    let info = ServerInfo {
        workspace_id: workspace.id.clone(),
        context_hash: context_hash.to_string(),
        base_url: format!("http://127.0.0.1:{port}"),
        password: password.clone(),
        port,
        pid: child.id().unwrap_or(0),
        model: workspace.model.clone(),
        models: workspace.models.clone(),
    };

    Ok((
        ServerHandle {
            port,
            password,
            child: Some(child),
            state: ContextProcessState::Active,
            context_hash: context_hash.to_string(),
            workspaces: vec![workspace.id.clone()],
            features: Vec::new(),
            model: workspace.model.clone(),
            models: workspace.models.clone(),
            last_activity_at: now_ms(),
            suspended_at: None,
            last_resume_ms: None,
            last_freed_bytes: None,
            leases: HashMap::new(),
        },
        info,
    ))
}

pub fn terminate(child: &mut Child) {
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status();
        return;
    }
    let _ = child.start_kill();
}

pub async fn stop(mut handle: ServerHandle) {
    if let Some(mut child) = handle.take_child() {
        stop_child(&mut child).await;
    }
}

/// Para un hijo ya extraído del handle. No toca dueños ni estado.
pub async fn stop_child(child: &mut Child) {
    terminate(child);
    if tokio::time::timeout(Duration::from_secs(5), child.wait())
        .await
        .is_err()
    {
        let _ = child.start_kill();
    }
}

pub fn is_alive(handle: &mut ServerHandle) -> bool {
    if handle.state != ContextProcessState::Active {
        return false;
    }
    handle
        .child
        .as_mut()
        .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[tokio::test]
    #[ignore]
    async fn serves_its_own_project() {
        let base = std::env::temp_dir().join(format!(
            "opentemplates-server-test-{}",
            uuid::Uuid::new_v4()
        ));
        let project = base.join("project");
        let config_dir = base.join("xdg/opencode");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&config_dir).unwrap();
        fs::write(
            config_dir.join("opencode.json"),
            r#"{"$schema":"https://opencode.ai/config.json"}"#,
        )
        .unwrap();

        let workspace = Workspace {
            id: "test".into(),
            name: "test".into(),
            project_path: project.to_string_lossy().to_string(),
            ..Workspace::default()
        };

        let bin = which::which("opencode").expect("opencode debe estar en PATH");
        let (handle, info) = spawn(&workspace, &base, &bin, "test-hash").await.unwrap();

        let client = reqwest::Client::new();
        let response = client
            .get(format!("{}/api/info", info.base_url))
            .basic_auth("opencode", Some(&info.password))
            .send()
            .await
            .unwrap();
        assert!(
            response.status().is_success(),
            "info: {}",
            response.status()
        );

        let directory = project.to_string_lossy().to_string();
        let response = client
            .post(format!("{}/api/session", info.base_url))
            .query(&[("location[directory]", directory.as_str())])
            .basic_auth("opencode", Some(&info.password))
            .json(&json!({ "title": "probe" }))
            .send()
            .await
            .unwrap();
        assert!(
            response.status().is_success(),
            "session: {}",
            response.status()
        );

        stop(handle).await;
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn redacta_palabra_password_y_su_valor_literal() {
        assert_eq!(
            redact_line("OPENCODE_SERVER_PASSWORD=secreto", Some("secreto")),
            "[password redactada]"
        );
        assert_eq!(
            redact_line("conexión con tok-123 falló", Some("tok-123")),
            "conexión con [password redactada] falló"
        );
        assert_eq!(
            redact_line("tok-123 tok-123", Some("tok-123")),
            "[password redactada] [password redactada]"
        );
        assert_eq!(
            redact_line("server listening on 127.0.0.1", Some("tok-123")),
            "server listening on 127.0.0.1"
        );
    }

    #[cfg(unix)]
    #[test]
    fn escribe_log_redactado_con_permisos_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-log-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("server.log");
        write_log(&path, "fallo con tok-123", Some("tok-123"));
        write_log(&path, "otra línea con Password=abc", Some("tok-123"));
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("fallo con [password redactada]"));
        assert!(content.contains("[password redactada]"));
        assert!(!content.contains("tok-123"));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::remove_dir_all(&dir).ok();
    }
}
