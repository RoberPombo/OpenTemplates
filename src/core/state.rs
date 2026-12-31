use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use crate::core::model::{AppSettings, Feature, ProfileManifest, Repo, Subprofile, Workspace};
use crate::core::server::ServerHandle;
use crate::core::store;

/// Un ticket de sesión solo sirve para la operación y la ruta exactas que el
/// usuario eligió en el diálogo nativo. Caduca para no dejar autorizaciones
/// vivas si la UI se queda a medias.
pub const SESSION_TICKET_TTL: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionFileMode {
    Read,
    Write,
}

impl SessionFileMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "read" => Some(Self::Read),
            "write" => Some(Self::Write),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
struct SessionFileTicket {
    mode: SessionFileMode,
    path: PathBuf,
    expires_at: SystemTime,
}

pub struct AppState {
    pub data_dir: PathBuf,
    /// Serializa todas las escrituras de stores para que una instantánea vieja
    /// no pueda pisar a otra más reciente.
    save_lock: Mutex<()>,
    pub workspaces: Mutex<Vec<Workspace>>,
    pub repos: Mutex<Vec<Repo>>,
    pub features: Mutex<Vec<Feature>>,
    pub profiles: Mutex<Vec<ProfileManifest>>,
    pub subprofiles: Mutex<Vec<Subprofile>>,
    pub goals: Mutex<HashMap<String, String>>,
    pub settings: Mutex<AppSettings>,
    pub servers: Mutex<HashMap<String, ServerHandle>>,
    /// Serializa arranques, reanudaciones, suspensiones y paradas.
    pub lifecycle: tokio::sync::Mutex<()>,
    pub notices: Mutex<Vec<String>>,
    session_tickets: Mutex<HashMap<String, SessionFileTicket>>,
    /// Proxies de preview activos por token de sesión.
    pub preview_proxies: Mutex<HashMap<String, crate::core::preview_proxy::PreviewProxy>>,
}

impl AppState {
    pub fn load(data_dir: PathBuf) -> Self {
        let (workspaces, mut notices) = store::load_workspaces(&data_dir);
        let mut repos = store::load_repos(&data_dir);
        let (mut features, feature_notices) = store::load_features(&data_dir);
        notices.extend(feature_notices);
        let (profiles, profile_notices) = store::load_profiles(&data_dir);
        notices.extend(profile_notices);
        let mut subprofiles = store::load_subprofiles(&data_dir);

        // Migración del modelo anterior: perfil del repo desde el workspace o su
        // base congelada, y un subperfil vacío por cada target existente.
        if store::migrate_repo_profiles(&data_dir, &mut repos, &workspaces) {
            if let Err(error) = store::save_repos(&data_dir, &repos) {
                notices.push(format!("No se pudo migrar el perfil de los repos: {error}"));
            } else {
                notices.push("Perfil de repo migrado desde los workspaces.".into());
            }
        }
        if store::migrate_target_subprofiles(&mut features, &mut subprofiles) {
            if let Err(error) = store::save_features(&data_dir, &features) {
                notices.push(format!("No se pudo migrar los subperfiles: {error}"));
            } else {
                let _ = store::save_subprofiles(&data_dir, &subprofiles);
                notices.push("Subperfiles de target creados vacíos.".into());
            }
        }

        let settings = store::load_settings(&data_dir);
        let goals = store::load_goals(&data_dir);
        let state = Self {
            data_dir,
            save_lock: Mutex::new(()),
            workspaces: Mutex::new(workspaces),
            repos: Mutex::new(repos),
            features: Mutex::new(features),
            profiles: Mutex::new(profiles),
            subprofiles: Mutex::new(subprofiles),
            goals: Mutex::new(goals),
            settings: Mutex::new(settings),
            servers: Mutex::new(HashMap::new()),
            lifecycle: tokio::sync::Mutex::new(()),
            notices: Mutex::new(notices),
            session_tickets: Mutex::new(HashMap::new()),
            preview_proxies: Mutex::new(HashMap::new()),
        };
        // Los procesos no sobreviven al cierre de la app. Los contextos con
        // dueños vivos se muestran suspendidos hasta que se usen.
        if let Err(error) = crate::core::context_lifecycle::hydrate_suspended(&state) {
            eprintln!("[opentemplates] no se pudieron hidratar contextos suspendidos: {error}");
        }
        state
    }

    /// Emite un token de un solo uso para la ruta canónica elegida en el
    /// diálogo nativo. Se guarda en memoria y no se persiste en disco.
    pub fn issue_session_ticket(
        &self,
        mode: SessionFileMode,
        path: PathBuf,
    ) -> Result<String, String> {
        let now = SystemTime::now();
        let mut tickets = self
            .session_tickets
            .lock()
            .map_err(|_| "estado bloqueado")?;
        tickets.retain(|_, ticket| ticket.expires_at > now);
        let token = uuid::Uuid::new_v4().simple().to_string();
        tickets.insert(
            token.clone(),
            SessionFileTicket {
                mode,
                path,
                expires_at: now + SESSION_TICKET_TTL,
            },
        );
        Ok(token)
    }

    /// Consume el token y comprueba que corresponde a esta operación y a la
    /// misma ruta canónica. Se elimina siempre, incluso si no valida, para que
    /// un token no se pueda reintentar.
    pub fn consume_session_ticket(
        &self,
        token: &str,
        mode: SessionFileMode,
        path: &Path,
    ) -> Result<(), String> {
        let mut tickets = self
            .session_tickets
            .lock()
            .map_err(|_| "estado bloqueado")?;
        let Some(ticket) = tickets.remove(token) else {
            return Err("Token de sesión inválido o ya usado".into());
        };
        if ticket.expires_at <= SystemTime::now() {
            return Err("El token de sesión ha caducado".into());
        }
        if ticket.mode != mode {
            return Err("El token no autoriza esta operación".into());
        }
        if ticket.path != path {
            return Err("La ruta no coincide con la elegida en el diálogo".into());
        }
        Ok(())
    }

    pub fn profiles_root(&self) -> PathBuf {
        crate::core::profiles::profiles_dir(&self.data_dir)
    }

    /// Raíz configurable de worktrees; por defecto `<appdata>/worktrees`.
    pub fn worktrees_root(&self) -> PathBuf {
        let configured = self
            .settings
            .lock()
            .ok()
            .and_then(|settings| settings.worktrees_root.clone())
            .filter(|root| !root.trim().is_empty());
        let root = match configured {
            Some(root) => expand_tilde(&root),
            None => self.data_dir.join("worktrees"),
        };
        let _ = fs::create_dir_all(&root);
        root
    }

    pub fn save(&self) -> Result<(), String> {
        let _guard = self.save_lock.lock().map_err(|_| "estado bloqueado")?;
        let workspaces = self
            .workspaces
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();
        let repos = self.repos.lock().map_err(|_| "estado bloqueado")?.clone();
        let features = self
            .features
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();
        let profiles = self
            .profiles
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();
        let subprofiles = self
            .subprofiles
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();
        let settings = self
            .settings
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();

        store::save_workspaces(&self.data_dir, &workspaces)?;
        store::save_repos(&self.data_dir, &repos)?;
        store::save_features(&self.data_dir, &features)?;
        store::save_profiles(&self.data_dir, &profiles)?;
        store::save_subprofiles(&self.data_dir, &subprofiles)?;
        store::save_settings(&self.data_dir, &settings)?;
        Ok(())
    }

    pub fn save_workspaces(&self) -> Result<(), String> {
        let _guard = self.save_lock.lock().map_err(|_| "estado bloqueado")?;
        let workspaces = self
            .workspaces
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();
        store::save_workspaces(&self.data_dir, &workspaces)
    }

    pub fn save_repos(&self) -> Result<(), String> {
        let _guard = self.save_lock.lock().map_err(|_| "estado bloqueado")?;
        let repos = self.repos.lock().map_err(|_| "estado bloqueado")?.clone();
        store::save_repos(&self.data_dir, &repos)
    }

    pub fn save_features(&self) -> Result<(), String> {
        let _guard = self.save_lock.lock().map_err(|_| "estado bloqueado")?;
        let features = self
            .features
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();
        store::save_features(&self.data_dir, &features)
    }

    pub fn save_profiles(&self) -> Result<(), String> {
        let _guard = self.save_lock.lock().map_err(|_| "estado bloqueado")?;
        let profiles = self
            .profiles
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();
        store::save_profiles(&self.data_dir, &profiles)
    }

    pub fn save_subprofiles(&self) -> Result<(), String> {
        let _guard = self.save_lock.lock().map_err(|_| "estado bloqueado")?;
        let subprofiles = self
            .subprofiles
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();
        store::save_subprofiles(&self.data_dir, &subprofiles)
    }

    pub fn save_settings(&self) -> Result<(), String> {
        let _guard = self.save_lock.lock().map_err(|_| "estado bloqueado")?;
        let settings = self
            .settings
            .lock()
            .map_err(|_| "estado bloqueado")?
            .clone();
        store::save_settings(&self.data_dir, &settings)
    }

    /// Objetivo serializado de una sesión, si existe.
    pub fn session_goal(&self, key: &str) -> Option<String> {
        self.goals
            .lock()
            .ok()
            .and_then(|goals| goals.get(key).cloned())
    }

    /// Guarda o borra (`None`) el objetivo de una sesión y persiste el mapa.
    pub fn set_session_goal(&self, key: &str, value: Option<String>) -> Result<(), String> {
        let _guard = self.save_lock.lock().map_err(|_| "estado bloqueado")?;
        let mut goals = self.goals.lock().map_err(|_| "estado bloqueado")?;
        match value {
            Some(raw) => {
                goals.insert(key.to_string(), raw);
            }
            None => {
                goals.remove(key);
            }
        }
        store::save_goals(&self.data_dir, &goals)
    }

    pub fn kill_all(&self) {
        if let Ok(mut servers) = self.servers.lock() {
            for (_, mut handle) in servers.drain() {
                if let Some(child) = handle.child.as_mut() {
                    crate::core::server::terminate(child);
                }
            }
        }
    }
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest);
    }
    PathBuf::from(path)
}

pub fn ensure_workspace_dir(data_dir: &Path, id: &str) -> PathBuf {
    let dir = data_dir.join("workspaces").join(id);
    let _ = fs::create_dir_all(dir.join("xdg/opencode"));
    let _ = fs::create_dir_all(dir.join("logs"));
    dir
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, mpsc};
    use std::thread;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-state-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn guardado_selectivo_escribe_solo_su_store() {
        let dir = temp_dir("selectivo");
        let state = AppState::load(dir.clone());
        state.workspaces.lock().unwrap().push(Workspace {
            id: "w1".into(),
            name: "Workspaces".into(),
            ..Workspace::default()
        });

        state.save_workspaces().unwrap();
        assert!(dir.join(store::WORKSPACES_FILE).is_file());
        assert!(!dir.join(store::REPOS_FILE).exists());
        assert!(!dir.join(store::FEATURES_FILE).exists());
        assert!(!dir.join(store::PROFILES_FILE).exists());
        assert!(!dir.join(store::SUBPROFILES_FILE).exists());

        state.settings.lock().unwrap().context_idle_minutes = 7;
        let before = fs::read_to_string(dir.join(store::WORKSPACES_FILE)).unwrap();
        state.save_settings().unwrap();
        let after = fs::read_to_string(dir.join(store::WORKSPACES_FILE)).unwrap();
        assert_eq!(
            before, after,
            "guardar settings no debe reescribir workspaces"
        );
        let settings = store::load_settings(&dir);
        assert_eq!(settings.context_idle_minutes, 7);
        assert!(!dir.join(store::REPOS_FILE).exists());

        state.repos.lock().unwrap().push(crate::core::model::Repo {
            id: "r1".into(),
            name: "Repo".into(),
            path: "/tmp/repo".into(),
            remote: None,
            provider: "none".into(),
            main_branch: "main".into(),
            profile_id: None,
            bootstrap: Vec::new(),
            created_at: 0,
            updated_at: 0,
        });
        state.save_repos().unwrap();
        assert!(dir.join(store::REPOS_FILE).is_file());
        assert_eq!(
            fs::read_to_string(dir.join(store::WORKSPACES_FILE)).unwrap(),
            before
        );

        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn save_global_y_selectivo_comparten_el_lock() {
        let dir = temp_dir("lock");
        let state = Arc::new(AppState::load(dir.clone()));
        let guard = state.save_lock.lock().unwrap();
        let (tx, rx) = mpsc::channel();
        let worker = {
            let state = Arc::clone(&state);
            thread::spawn(move || {
                let result = state.save_workspaces();
                tx.send(result).unwrap();
            })
        };
        assert!(
            rx.recv_timeout(Duration::from_millis(100)).is_err(),
            "un guardado no debe adelantar a otro que ya tiene el lock"
        );
        drop(guard);
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Ok(()));
        worker.join().unwrap();

        let guard = state.save_lock.lock().unwrap();
        let (tx, rx) = mpsc::channel();
        let worker = {
            let state = Arc::clone(&state);
            thread::spawn(move || {
                let result = state.save();
                tx.send(result).unwrap();
            })
        };
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
        drop(guard);
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Ok(()));
        worker.join().unwrap();
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn guardados_concurrentes_no_pierden_ni_corrompen_datos() {
        let dir = temp_dir("concurrente");
        let state = Arc::new(AppState::load(dir.clone()));
        let threads = 4;
        let per_thread = 15;
        let workers: Vec<_> = (0..threads)
            .map(|thread_id| {
                let state = Arc::clone(&state);
                thread::spawn(move || {
                    for index in 0..per_thread {
                        state.workspaces.lock().unwrap().push(Workspace {
                            id: format!("w-{thread_id}-{index}"),
                            name: format!("Workspace {thread_id}-{index}"),
                            ..Workspace::default()
                        });
                        state.save_workspaces().unwrap();
                    }
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }

        let (workspaces, warnings) = store::load_workspaces(&dir);
        assert!(warnings.is_empty());
        assert_eq!(workspaces.len(), threads * per_thread);
        let unique: std::collections::HashSet<_> = workspaces
            .iter()
            .map(|workspace| workspace.id.as_str())
            .collect();
        assert_eq!(unique.len(), threads * per_thread);
        assert!(!dir.join(".workspaces.json.tmp").exists());
        fs::remove_dir_all(dir).ok();
    }
}
