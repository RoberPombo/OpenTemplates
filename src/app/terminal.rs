//! Estado de UI del dock de terminal por workspace: sesiones PTY, parser
//! `vt100`, snapshots y mapeo a los modelos de Slint.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use slint::Color;

use crate::core::domain::terminal::TerminalState;
use crate::core::state::AppState;
use crate::core::terminal::{
    DEFAULT_TERMINAL_COLS, DEFAULT_TERMINAL_ROWS, MAX_TERMINAL_COLS, MAX_TERMINAL_ROWS, PtyEvent,
    PtySession, TerminalColor, TerminalScreen, TerminalSpan,
};
use crate::{TerminalLineItem, TerminalSpanItem};

pub fn parse_terminal_size(rows: &str, cols: &str) -> Result<(u16, u16), String> {
    let parse = |raw: &str, label: &str, max: u16| -> Result<u16, String> {
        raw.trim()
            .parse::<u16>()
            .ok()
            .filter(|value| (1..=max).contains(value))
            .ok_or_else(|| format!("{label} debe ser un número entre 1 y {max}"))
    };
    let rows = parse(rows, "El número de filas", MAX_TERMINAL_ROWS)?;
    let cols = parse(cols, "El número de columnas", MAX_TERMINAL_COLS)?;
    Ok((rows, cols))
}

pub fn default_terminal_size() -> (u16, u16) {
    (DEFAULT_TERMINAL_ROWS, DEFAULT_TERMINAL_COLS)
}

pub fn workspace_cwd(state: &AppState, workspace_id: &str) -> Result<PathBuf, String> {
    let project_path = {
        let workspaces = state
            .workspaces
            .lock()
            .map_err(|_| "estado bloqueado".to_string())?;
        workspaces
            .iter()
            .find(|workspace| workspace.id == workspace_id)
            .map(|workspace| workspace.project_path.clone())
            .ok_or_else(|| format!("El workspace '{workspace_id}' no existe"))?
    };
    let path = PathBuf::from(&project_path);
    if !path.is_dir() {
        return Err(format!(
            "La carpeta del workspace no existe: {project_path}"
        ));
    }
    Ok(std::fs::canonicalize(&path).unwrap_or(path))
}

#[derive(Debug, Clone)]
pub struct TerminalSnapshot {
    pub workspace_id: String,
    pub state: TerminalState,
    pub status: String,
    pub rows: u16,
    pub cols: u16,
    pub lines: Vec<TerminalLineItem>,
    pub spans: Vec<TerminalSpanItem>,
}

impl TerminalSnapshot {
    pub fn connected(&self) -> bool {
        self.state == TerminalState::Connected
    }
}

struct WorkspaceTerminal {
    session_id: String,
    screen: TerminalScreen,
    session: Option<PtySession>,
    pid: Option<u32>,
    rows: u16,
    cols: u16,
    state: TerminalState,
    exit_code: Option<i32>,
    error: Option<String>,
    render_pending: bool,
}

pub struct TerminalManager {
    sessions: HashMap<String, WorkspaceTerminal>,
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    /// Crea (o devuelve) el placeholder de una terminal para el workspace.
    /// El segundo valor indica si hay que lanzar la PTY.
    pub fn begin_open(&mut self, workspace_id: &str, rows: u16, cols: u16) -> (String, bool) {
        if let Some(existing) = self.sessions.get(workspace_id) {
            return (existing.session_id.clone(), false);
        }
        let rows = rows.clamp(1, MAX_TERMINAL_ROWS);
        let cols = cols.clamp(1, MAX_TERMINAL_COLS);
        let session_id = uuid::Uuid::new_v4().simple().to_string();
        self.sessions.insert(
            workspace_id.to_string(),
            WorkspaceTerminal {
                session_id: session_id.clone(),
                screen: TerminalScreen::new(rows, cols),
                session: None,
                pid: None,
                rows,
                cols,
                state: TerminalState::Creating,
                exit_code: None,
                error: None,
                render_pending: false,
            },
        );
        (session_id, true)
    }

    /// Sustituye la terminal del workspace por un placeholder nuevo y
    /// devuelve la sesión anterior para cerrarla fuera del lock.
    pub fn begin_restart(
        &mut self,
        workspace_id: &str,
        rows: u16,
        cols: u16,
    ) -> (String, Option<PtySession>) {
        let previous = self
            .sessions
            .remove(workspace_id)
            .and_then(|terminal| terminal.session);
        let (session_id, _) = self.begin_open(workspace_id, rows, cols);
        (session_id, previous)
    }

    pub fn attach(
        &mut self,
        workspace_id: &str,
        session_id: &str,
        session: PtySession,
        pid: Option<u32>,
    ) -> Result<TerminalSnapshot, PtySession> {
        let Some(terminal) = self.sessions.get_mut(workspace_id) else {
            return Err(session);
        };
        if terminal.session_id != session_id {
            return Err(session);
        }
        terminal.session = Some(session);
        terminal.pid = pid;
        terminal.state = TerminalState::Connected;
        terminal.error = None;
        Ok(self.snapshot(workspace_id).expect("terminal recién adjuntada"))
    }

    pub fn fail_open(
        &mut self,
        workspace_id: &str,
        session_id: &str,
        error: &str,
    ) -> Option<TerminalSnapshot> {
        let terminal = self.sessions.get_mut(workspace_id)?;
        if terminal.session_id != session_id {
            return None;
        }
        terminal.session = None;
        terminal.state = TerminalState::Dropped;
        terminal.error = Some(error.to_string());
        self.snapshot(workspace_id)
    }

    /// Aplica un evento de la PTY y devuelve el workspace si hay que programar
    /// un repintado de la UI (coalescido con `render_pending`).
    pub fn handle_event(&mut self, session_id: &str, event: PtyEvent) -> Option<String> {
        let workspace_id = self
            .sessions
            .iter()
            .find(|(_, terminal)| terminal.session_id == session_id)
            .map(|(workspace_id, _)| workspace_id.clone())?;
        let terminal = self.sessions.get_mut(&workspace_id)?;
        match event {
            PtyEvent::Output(bytes) => terminal.screen.process(&bytes),
            PtyEvent::Exited(code) => {
                terminal.state = TerminalState::Exited;
                terminal.exit_code = code;
            }
        }
        if terminal.render_pending {
            None
        } else {
            terminal.render_pending = true;
            Some(workspace_id)
        }
    }

    pub fn clear_render_pending(&mut self, workspace_id: &str) {
        if let Some(terminal) = self.sessions.get_mut(workspace_id) {
            terminal.render_pending = false;
        }
    }

    pub fn snapshot(&self, workspace_id: &str) -> Option<TerminalSnapshot> {
        let terminal = self.sessions.get(workspace_id)?;
        let rendered = terminal.screen.render();
        let lines = (0..terminal.screen.rows())
            .map(|line| TerminalLineItem { line: i32::from(line) })
            .collect();
        let status = status_text(
            terminal.state,
            terminal.pid,
            terminal.rows,
            terminal.cols,
            terminal.exit_code,
            terminal.error.as_deref(),
        );
        Some(TerminalSnapshot {
            workspace_id: workspace_id.to_string(),
            state: terminal.state,
            status,
            rows: terminal.rows,
            cols: terminal.cols,
            lines,
            spans: span_items(&rendered),
        })
    }

    pub fn write_input(&self, workspace_id: &str, bytes: &[u8]) -> Result<(), String> {
        let terminal = self
            .sessions
            .get(workspace_id)
            .ok_or_else(|| "No hay terminal abierta para este workspace".to_string())?;
        if terminal.state == TerminalState::Exited {
            return Err("La terminal está finalizada; reiníciala para escribir".into());
        }
        let Some(session) = terminal.session.as_ref() else {
            return Err("La terminal se está iniciando; espera un momento".into());
        };
        session.write_input(bytes)
    }

    pub fn resize(
        &mut self,
        workspace_id: &str,
        rows: u16,
        cols: u16,
    ) -> Result<TerminalSnapshot, String> {
        let rows = rows.clamp(1, MAX_TERMINAL_ROWS);
        let cols = cols.clamp(1, MAX_TERMINAL_COLS);
        let terminal = self
            .sessions
            .get_mut(workspace_id)
            .ok_or_else(|| "No hay terminal abierta para este workspace".to_string())?;
        if terminal.state == TerminalState::Exited {
            return Err("La terminal está finalizada; reiníciala para redimensionar".into());
        }
        let session = terminal
            .session
            .as_ref()
            .ok_or_else(|| "La terminal se está iniciando; espera un momento".to_string())?;
        session.resize(rows, cols)?;
        terminal.screen.resize(rows, cols);
        terminal.rows = rows;
        terminal.cols = cols;
        self.snapshot(workspace_id)
            .ok_or_else(|| "No hay terminal abierta para este workspace".to_string())
    }

    pub fn take_session(&mut self, workspace_id: &str) -> (bool, Option<PtySession>) {
        match self.sessions.remove(workspace_id) {
            Some(terminal) => (true, terminal.session),
            None => (false, None),
        }
    }

    pub fn take_all_sessions(&mut self) -> Vec<PtySession> {
        self.sessions
            .drain()
            .filter_map(|(_, terminal)| terminal.session)
            .collect()
    }
}

fn status_text(
    state: TerminalState,
    pid: Option<u32>,
    rows: u16,
    cols: u16,
    exit_code: Option<i32>,
    error: Option<&str>,
) -> String {
    match state {
        TerminalState::Creating => "Iniciando terminal…".to_string(),
        TerminalState::Connecting => "Conectando terminal…".to_string(),
        TerminalState::Connected => match pid {
            Some(pid) => format!("Conectado · PID {pid} · {cols}×{rows}"),
            None => format!("Conectado · {cols}×{rows}"),
        },
        TerminalState::Exited => match exit_code {
            Some(code) => format!("Terminal finalizada (código {code}) · {cols}×{rows}"),
            None => format!("Terminal finalizada · {cols}×{rows}"),
        },
        TerminalState::Dropped => match error {
            Some(error) => format!("Terminal no disponible: {error}"),
            None => "Sin terminal".to_string(),
        },
    }
}

pub fn span_items(lines: &[Vec<TerminalSpan>]) -> Vec<TerminalSpanItem> {
    let mut items = Vec::new();
    for (line_index, spans) in lines.iter().enumerate() {
        for span in spans {
            items.push(TerminalSpanItem {
                line: line_index as i32,
                text: span.text.as_str().into(),
                color: to_slint_color(span.color),
                bold: span.bold,
            });
        }
    }
    items
}

fn to_slint_color(color: TerminalColor) -> Color {
    let (r, g, b) = color.rgb().unwrap_or((0xe7, 0xed, 0xf4));
    Color::from_rgb_u8(r, g, b)
}

pub fn lock_terminals(
    terminals: &Mutex<TerminalManager>,
) -> MutexGuard<'_, TerminalManager> {
    terminals
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{Workspace, WorkspaceMode};
    use crate::core::store;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-terminal-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn valida_tamano_de_terminal() {
        assert_eq!(parse_terminal_size("24", "100").unwrap(), (24, 100));
        assert_eq!(parse_terminal_size(" 1 ", " 500 ").unwrap(), (1, 500));
        assert!(parse_terminal_size("0", "100").is_err());
        assert!(parse_terminal_size("24", "501").is_err());
        assert!(parse_terminal_size("abc", "100").is_err());
        assert_eq!(
            parse_terminal_size("24", "1000").unwrap_err(),
            "El número de columnas debe ser un número entre 1 y 500"
        );
    }

    #[test]
    fn placeholder_procesa_salida_y_marca_finalizada() {
        let mut manager = TerminalManager::new();
        let (session_id, created) = manager.begin_open("w1", 4, 30);
        assert!(created);
        let snapshot = manager.snapshot("w1").unwrap();
        assert_eq!(snapshot.state, TerminalState::Creating);
        assert_eq!(snapshot.lines.len(), 4);
        assert_eq!(snapshot.status, "Iniciando terminal…");

        assert!(manager.write_input("w1", b"x").is_err());
        assert!(manager.resize("w1", 5, 40).is_err());

        let workspace = manager
            .handle_event(&session_id, PtyEvent::Output(b"hola\x1b[31m rojo".to_vec()))
            .unwrap();
        assert_eq!(workspace, "w1");
        // Mientras hay un repintado pendiente los eventos se coalescen.
        assert!(
            manager
                .handle_event(&session_id, PtyEvent::Output(b"!".to_vec()))
                .is_none()
        );
        manager.clear_render_pending("w1");
        let snapshot = manager.snapshot("w1").unwrap();
        let text: String = snapshot
            .spans
            .iter()
            .map(|span| span.text.to_string())
            .collect();
        assert_eq!(text, "hola rojo!");

        let workspace = manager
            .handle_event(&session_id, PtyEvent::Exited(Some(3)))
            .unwrap();
        assert_eq!(workspace, "w1");
        let snapshot = manager.snapshot("w1").unwrap();
        assert_eq!(snapshot.state, TerminalState::Exited);
        assert!(snapshot.status.contains("código 3"));
        assert!(manager.write_input("w1", b"x").is_err());

        let (existed, session) = manager.take_session("w1");
        assert!(existed);
        assert!(session.is_none());
        assert!(manager.snapshot("w1").is_none());
        // Un evento tardío de una sesión cerrada se ignora.
        assert!(manager.handle_event(&session_id, PtyEvent::Output(b"x".to_vec())).is_none());
    }

    #[test]
    fn open_existente_no_crea_otro_y_fallo_marca_error() {
        let mut manager = TerminalManager::new();
        let (first, created) = manager.begin_open("w1", 24, 100);
        assert!(created);
        let (second, created) = manager.begin_open("w1", 10, 20);
        assert!(!created);
        assert_eq!(first, second);

        let snapshot = manager.fail_open("w1", &first, "sin shell").unwrap();
        assert_eq!(snapshot.state, TerminalState::Dropped);
        assert!(snapshot.status.contains("sin shell"));
        assert!(manager.fail_open("w1", "otra-sesion", "x").is_none());

        let (restarted_id, old) = manager.begin_restart("w1", 12, 30);
        assert_ne!(restarted_id, first);
        assert!(old.is_none());
        let snapshot = manager.snapshot("w1").unwrap();
        assert_eq!(snapshot.rows, 12);
        assert_eq!(snapshot.cols, 30);
        assert_eq!(snapshot.state, TerminalState::Creating);
    }

    #[test]
    fn convierte_spans_a_items_slint_con_color() {
        let lines = vec![
            vec![
                TerminalSpan {
                    text: "rojo".into(),
                    color: TerminalColor::Rgb(205, 49, 49),
                    bold: false,
                },
                TerminalSpan {
                    text: "normal".into(),
                    color: TerminalColor::Default,
                    bold: true,
                },
            ],
            vec![],
        ];
        let items = span_items(&lines);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].line, 0);
        assert_eq!(items[0].text, "rojo");
        assert_eq!(items[0].color, Color::from_rgb_u8(205, 49, 49));
        assert!(!items[0].bold);
        assert_eq!(items[1].line, 0);
        assert!(items[1].bold);
        assert_eq!(items[1].color, Color::from_rgb_u8(0xe7, 0xed, 0xf4));
    }

    #[test]
    fn resuelve_carpeta_del_workspace() {
        let root = temp_dir("cwd");
        let data = root.join("data");
        let project = root.join("proyecto");
        std::fs::create_dir_all(&project).unwrap();
        store::save_workspaces(
            &data,
            &[Workspace {
                id: "w1".into(),
                name: "Uno".into(),
                project_path: project.to_string_lossy().to_string(),
                mode: WorkspaceMode::Adhoc,
                ..Workspace::default()
            }],
        )
        .unwrap();
        let state = AppState::load(data);
        let cwd = workspace_cwd(&state, "w1").unwrap();
        assert_eq!(cwd, std::fs::canonicalize(&project).unwrap());
        assert!(workspace_cwd(&state, "no-existe").is_err());

        let missing = root.join("no-existe");
        store::save_workspaces(
            &root.join("data2"),
            &[Workspace {
                id: "w2".into(),
                name: "Dos".into(),
                project_path: missing.to_string_lossy().to_string(),
                mode: WorkspaceMode::Adhoc,
                ..Workspace::default()
            }],
        )
        .unwrap();
        let state2 = AppState::load(root.join("data2"));
        assert!(workspace_cwd(&state2, "w2").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
