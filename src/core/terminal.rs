//! Emulador de terminal mínimo (`vt100`) y sesión PTY nativa
//! (`portable-pty`) para el dock de terminal por workspace.
//!
//! La UI no depende de los tipos de `vt100`/`portable-pty`: este módulo
//! entrega texto con color ya resuelto y una sesión con escritura, resize y
//! cierre que mata el proceso y espera a su hilo lector.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use portable_pty::{
    Child, ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system,
};

pub const DEFAULT_TERMINAL_ROWS: u16 = 24;
pub const DEFAULT_TERMINAL_COLS: u16 = 100;
pub const MAX_TERMINAL_ROWS: u16 = 500;
pub const MAX_TERMINAL_COLS: u16 = 500;
const SCROLLBACK_LINES: usize = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalColor {
    Default,
    Rgb(u8, u8, u8),
}

impl TerminalColor {
    pub fn rgb(self) -> Option<(u8, u8, u8)> {
        match self {
            Self::Default => None,
            Self::Rgb(r, g, b) => Some((r, g, b)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalSpan {
    pub text: String,
    pub color: TerminalColor,
    pub bold: bool,
}

/// Estado visible de una terminal: parser `vt100` con scrollback acotado.
pub struct TerminalScreen {
    parser: vt100::Parser,
    rows: u16,
    cols: u16,
}

impl TerminalScreen {
    pub fn new(rows: u16, cols: u16) -> Self {
        let rows = clamp_dim(rows, MAX_TERMINAL_ROWS);
        let cols = clamp_dim(cols, MAX_TERMINAL_COLS);
        let parser = vt100::Parser::new(
            std::num::NonZeroU16::new(rows).expect("filas >= 1"),
            std::num::NonZeroU16::new(cols).expect("columnas >= 1"),
            SCROLLBACK_LINES,
        );
        Self { parser, rows, cols }
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }

    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn process(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        self.rows = clamp_dim(rows, MAX_TERMINAL_ROWS);
        self.cols = clamp_dim(cols, MAX_TERMINAL_COLS);
        self.parser.set_size(
            std::num::NonZeroU16::new(self.rows).expect("filas >= 1"),
            std::num::NonZeroU16::new(self.cols).expect("columnas >= 1"),
        );
    }

    pub fn plain_text(&self) -> String {
        self.parser.screen().contents()
    }

    pub fn cursor(&self) -> (u16, u16) {
        self.parser.screen().cursor_position()
    }

    /// Devuelve una fila por línea visible, agrupando celdas con el mismo
    /// color/negrita en spans y recortando espacios finales.
    pub fn render(&self) -> Vec<Vec<TerminalSpan>> {
        let screen = self.parser.screen();
        let mut lines = Vec::with_capacity(self.rows as usize);
        for row in 0..self.rows {
            let mut spans: Vec<TerminalSpan> = Vec::new();
            for col in 0..self.cols {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let text = if cell.has_contents() {
                    cell.contents()
                } else {
                    " "
                };
                let bold = cell.bold();
                let color = map_color(cell.fgcolor(), bold);
                if let Some(last) = spans.last_mut()
                    && last.color == color
                    && last.bold == bold
                {
                    last.text.push_str(text);
                } else {
                    spans.push(TerminalSpan {
                        text: text.to_string(),
                        color,
                        bold,
                    });
                }
            }
            trim_trailing_spaces(&mut spans);
            lines.push(spans);
        }
        lines
    }
}

fn clamp_dim(value: u16, max: u16) -> u16 {
    value.clamp(1, max)
}

fn trim_trailing_spaces(spans: &mut Vec<TerminalSpan>) {
    while let Some(last) = spans.last_mut() {
        let trimmed = last.text.trim_end_matches(' ');
        if trimmed.len() == last.text.len() {
            break;
        }
        last.text.truncate(trimmed.len());
        if last.text.is_empty() {
            spans.pop();
        }
    }
}

fn map_color(color: vt100::Color, bold: bool) -> TerminalColor {
    match color {
        vt100::Color::Default => TerminalColor::Default,
        vt100::Color::Idx(idx) => {
            let idx = if bold && idx < 8 { idx + 8 } else { idx };
            let (r, g, b) = ansi_index_rgb(idx);
            TerminalColor::Rgb(r, g, b)
        }
        vt100::Color::Rgb(r, g, b) => TerminalColor::Rgb(r, g, b),
    }
}

fn ansi_index_rgb(index: u8) -> (u8, u8, u8) {
    const ANSI_16: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (205, 49, 49),
        (13, 188, 121),
        (229, 229, 16),
        (36, 114, 200),
        (188, 63, 188),
        (17, 168, 205),
        (229, 229, 229),
        (102, 102, 102),
        (241, 76, 76),
        (35, 209, 139),
        (245, 245, 67),
        (59, 142, 234),
        (214, 112, 214),
        (41, 184, 219),
        (255, 255, 255),
    ];
    match index {
        0..=15 => ANSI_16[index as usize],
        16..=231 => {
            const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
            let idx = index - 16;
            let r = LEVELS[(idx / 36) as usize];
            let g = LEVELS[((idx % 36) / 6) as usize];
            let b = LEVELS[(idx % 6) as usize];
            (r, g, b)
        }
        232..=255 => {
            let level = 8 + (index as u16 - 232) * 10;
            let level = level.min(255) as u8;
            (level, level, level)
        }
    }
}

/// Eventos que el hilo lector de la PTY entrega al propietario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyEvent {
    Output(Vec<u8>),
    Exited(Option<i32>),
}

type PtyEventHandler = Box<dyn Fn(PtyEvent) + Send + Sync + 'static>;

/// Sesión PTY viva. El hilo lector drena la salida sin bloquear la UI y el
/// cierre termina el proceso, cierra los descriptores y espera al lector.
pub struct PtySession {
    master: Option<Box<dyn MasterPty + Send>>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    reader: Option<JoinHandle<()>>,
    pid: Option<u32>,
    closed: AtomicBool,
}

impl PtySession {
    /// Abre una shell en `cwd` con la shell por defecto del sistema
    /// (`$SHELL`/`/bin/sh` en Unix, `%COMSPEC%`/`cmd.exe` en Windows).
    pub fn spawn(
        cwd: &Path,
        rows: u16,
        cols: u16,
        on_event: impl Fn(PtyEvent) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        Self::spawn_with_shell(cwd, rows, cols, None, on_event)
    }

    fn spawn_with_shell(
        cwd: &Path,
        rows: u16,
        cols: u16,
        shell: Option<&str>,
        on_event: impl Fn(PtyEvent) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        if !cwd.is_dir() {
            return Err(format!(
                "La carpeta del workspace no existe: {}",
                cwd.display()
            ));
        }
        let rows = clamp_dim(rows, MAX_TERMINAL_ROWS);
        let cols = clamp_dim(cols, MAX_TERMINAL_COLS);
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| format!("No se pudo abrir la PTY: {err}"))?;

        let shell = shell
            .map(str::to_string)
            .unwrap_or_else(default_shell);
        let mut command = CommandBuilder::new(&shell);
        command.cwd(cwd);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|err| format!("No se pudo ejecutar la shell '{shell}': {err}"))?;
        drop(pair.slave);

        let pid = child.process_id();
        let killer = child.clone_killer();
        let mut child = child;
        let reader = match pair.master.try_clone_reader() {
            Ok(reader) => reader,
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("No se pudo leer de la PTY: {err}"));
            }
        };
        let writer = match pair.master.take_writer() {
            Ok(writer) => writer,
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("No se pudo escribir en la PTY: {err}"));
            }
        };

        let handler: PtyEventHandler = Box::new(on_event);
        let child = Arc::new(Mutex::new(child));
        let child_for_reader = Arc::clone(&child);
        let thread = match std::thread::Builder::new()
            .name(format!("pty-reader-{}", pid.unwrap_or(0)))
            .spawn(move || {
                let mut reader = reader;
                let mut buffer = [0u8; 4096];
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(read) => handler(PtyEvent::Output(buffer[..read].to_vec())),
                        Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
                let code = {
                    let mut guard = lock_child(&child_for_reader);
                    guard
                        .wait()
                        .ok()
                        .map(|status| status.exit_code() as i32)
                };
                handler(PtyEvent::Exited(code));
            })
        {
            Ok(thread) => thread,
            Err(err) => {
                let mut guard = lock_child(&child);
                let _ = guard.kill();
                let _ = guard.wait();
                return Err(format!(
                    "No se pudo crear el hilo lector de la PTY: {err}"
                ));
            }
        };

        Ok(Self {
            master: Some(pair.master),
            writer: Mutex::new(Some(writer)),
            killer,
            reader: Some(thread),
            pid,
            closed: AtomicBool::new(false),
        })
    }

    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    pub fn write_input(&self, bytes: &[u8]) -> Result<(), String> {
        if self.closed.load(Ordering::SeqCst) {
            return Err("La terminal está cerrada".into());
        }
        let mut guard = self
            .writer
            .lock()
            .map_err(|_| "No se pudo escribir en la terminal".to_string())?;
        let writer = guard
            .as_mut()
            .ok_or_else(|| "La terminal está cerrada".to_string())?;
        writer
            .write_all(bytes)
            .and_then(|()| writer.flush())
            .map_err(|err| format!("No se pudo enviar entrada a la terminal: {err}"))
    }

    pub fn resize(&self, rows: u16, cols: u16) -> Result<(), String> {
        if self.closed.load(Ordering::SeqCst) {
            return Err("La terminal está cerrada".into());
        }
        let Some(master) = self.master.as_ref() else {
            return Err("La terminal está cerrada".into());
        };
        master
            .resize(PtySize {
                rows: clamp_dim(rows, MAX_TERMINAL_ROWS),
                cols: clamp_dim(cols, MAX_TERMINAL_COLS),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| format!("No se pudo redimensionar la terminal: {err}"))
    }

    /// Termina el proceso (shell y grupo en primer plano), cierra la PTY y
    /// espera brevemente al hilo lector para no dejar procesos huérfanos.
    pub fn close(&mut self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        self.signal_termination();
        if let Ok(mut guard) = self.writer.lock() {
            *guard = None;
        }
        if let Some(handle) = self.reader.take() {
            let deadline = Instant::now() + Duration::from_millis(500);
            while !handle.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            if !handle.is_finished() {
                self.signal_kill();
                let deadline = Instant::now() + Duration::from_millis(300);
                while !handle.is_finished() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
            if handle.is_finished() {
                let _ = handle.join();
            }
        }
        self.master = None;
    }

    fn signal_termination(&mut self) {
        #[cfg(unix)]
        {
            if let Some(pid) = self.pid {
                kill_process_group(pid, libc::SIGHUP);
                if let Some(fd) = self.master.as_ref().and_then(|master| master.as_raw_fd()) {
                    let foreground = unsafe { libc::tcgetpgrp(fd) };
                    if foreground > 0 && foreground != pid as i32 {
                        kill_process_group(foreground as u32, libc::SIGHUP);
                    }
                }
            }
        }
        let _ = self.killer.kill();
    }

    fn signal_kill(&mut self) {
        if let Some(pid) = self.pid {
            #[cfg(unix)]
            {
                kill_process_group(pid, libc::SIGKILL);
                if let Some(fd) = self.master.as_ref().and_then(|master| master.as_raw_fd()) {
                    let foreground = unsafe { libc::tcgetpgrp(fd) };
                    if foreground > 0 && foreground != pid as i32 {
                        kill_process_group(foreground as u32, libc::SIGKILL);
                    }
                }
            }
            #[cfg(not(unix))]
            let _ = pid;
        }
        let _ = self.killer.kill();
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(not(windows))]
fn default_shell() -> String {
    if let Ok(shell) = std::env::var("SHELL") {
        let shell = shell.trim();
        if !shell.is_empty() && Path::new(shell).is_file() {
            return shell.to_string();
        }
    }
    "/bin/sh".to_string()
}

#[cfg(windows)]
fn default_shell() -> String {
    if let Ok(shell) = std::env::var("COMSPEC") {
        let shell = shell.trim();
        if !shell.is_empty() && Path::new(shell).is_file() {
            return shell.to_string();
        }
    }
    "cmd.exe".to_string()
}

fn lock_child(child: &Mutex<Box<dyn Child + Send + Sync>>) -> std::sync::MutexGuard<'_, Box<dyn Child + Send + Sync>> {
    child
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(unix)]
fn kill_process_group(pid: u32, signal: libc::c_int) {
    unsafe {
        libc::kill(-(pid as i32), signal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::path::PathBuf;
    #[cfg(unix)]
    use std::sync::mpsc;

    #[cfg(unix)]
    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-terminal-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn plain(screen: &TerminalScreen) -> String {
        screen.plain_text().trim_end().to_string()
    }

    #[test]
    fn procesa_texto_basico_y_salto_de_linea() {
        let mut screen = TerminalScreen::new(6, 20);
        screen.process(b"hola\r\nmundo");
        let text = plain(&screen);
        assert!(text.starts_with("hola\nmundo"), "texto: {text:?}");
        assert_eq!(screen.cursor(), (1, 5));
        let lines = screen.render();
        assert_eq!(lines.len(), 6);
        assert_eq!(lines[0][0].text, "hola");
        assert_eq!(lines[1][0].text, "mundo");
        assert!(lines[2].is_empty());
    }

    #[test]
    fn mapea_colores_ansi_rgb_negrita_y_agrupa_spans() {
        let mut screen = TerminalScreen::new(4, 40);
        screen.process(b"\x1b[31mrojo\x1b[0m normal \x1b[1;32mverde\x1b[38;2;1;2;3mrgb\x1b[0m");
        let lines = screen.render();
        let spans = &lines[0];
        assert_eq!(spans.len(), 4, "spans: {spans:?}");
        assert_eq!(spans[0].text, "rojo");
        assert_eq!(spans[0].color, TerminalColor::Rgb(205, 49, 49));
        assert!(!spans[0].bold);
        assert_eq!(spans[1].text, " normal ");
        assert_eq!(spans[1].color, TerminalColor::Default);
        assert_eq!(spans[2].text, "verde");
        assert_eq!(spans[2].color, TerminalColor::Rgb(35, 209, 139));
        assert!(spans[2].bold);
        assert_eq!(spans[3].text, "rgb");
        assert_eq!(spans[3].color, TerminalColor::Rgb(1, 2, 3));
    }

    #[test]
    fn soporta_256_colores_y_secuencias_de_control() {
        let mut screen = TerminalScreen::new(4, 30);
        screen.process(b"\x1b[38;5;196mR\x1b[38;5;232mg\x1b[0m");
        let spans = &screen.render()[0];
        assert_eq!(spans[0].color, TerminalColor::Rgb(255, 0, 0));
        assert_eq!(spans[1].color, TerminalColor::Rgb(8, 8, 8));

        screen.process(b"\r\x1b[2K\x1b[34mazul");
        let text = plain(&screen);
        assert_eq!(text, "azul");
        let spans = &screen.render()[0];
        assert_eq!(spans[0].color, TerminalColor::Rgb(36, 114, 200));
    }

    #[test]
    fn redimensiona_y_conserva_el_contenido_visible() {
        let mut screen = TerminalScreen::new(2, 10);
        screen.process(b"uno\r\ndos\r\ntres");
        screen.resize(5, 12);
        assert_eq!(screen.rows(), 5);
        assert_eq!(screen.cols(), 12);
        assert_eq!(screen.render().len(), 5);
        assert_eq!(plain(&screen).lines().last(), Some("tres"));
        let clamped = TerminalScreen::new(0, 0);
        assert_eq!(clamped.rows(), 1);
        assert_eq!(clamped.cols(), 1);
    }

    #[cfg(unix)]
    fn wait_for_output(
        rx: &mpsc::Receiver<PtyEvent>,
        needle: &str,
        timeout: Duration,
    ) -> String {
        let deadline = Instant::now() + timeout;
        let mut collected = Vec::new();
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(remaining.min(Duration::from_millis(100))) {
                Ok(PtyEvent::Output(bytes)) => {
                    collected.extend_from_slice(&bytes);
                    if String::from_utf8_lossy(&collected).contains(needle) {
                        return String::from_utf8_lossy(&collected).to_string();
                    }
                }
                Ok(PtyEvent::Exited(_)) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        String::from_utf8_lossy(&collected).to_string()
    }

    #[cfg(unix)]
    fn wait_for_exit(rx: &mpsc::Receiver<PtyEvent>, timeout: Duration) -> Option<Option<i32>> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(remaining.min(Duration::from_millis(100))) {
                Ok(PtyEvent::Exited(code)) => return Some(code),
                Ok(PtyEvent::Output(_)) => continue,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        None
    }

    #[cfg(unix)]
    fn pid_alive(pid: u32) -> bool {
        let result = unsafe { libc::kill(pid as i32, 0) };
        if result == 0 {
            return true;
        }
        std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
    }

    #[cfg(unix)]
    #[test]
    fn pty_ejecuta_shell_escribe_lee_redimensiona_y_cierra() {
        let dir = temp_dir("pty");
        let (tx, rx) = mpsc::channel();
        let tx_output = tx.clone();
        let session = PtySession::spawn_with_shell(
            &dir,
            24,
            80,
            Some("/bin/sh"),
            move |event| {
                let _ = tx_output.send(event);
            },
        )
        .unwrap();
        let pid = session.pid().expect("pid de la shell");
        assert!(pid_alive(pid));
        session
            .write_input(b"echo PTY_$((40+2)); pwd; echo FIN_PTY_$((40+2))\n")
            .unwrap();
        let output = wait_for_output(&rx, "FIN_PTY_42", Duration::from_secs(5));
        assert!(output.contains("PTY_42"), "salida: {output:?}");
        assert!(output.contains("FIN_PTY_42"), "salida: {output:?}");
        let canonical = std::fs::canonicalize(&dir).unwrap();
        assert!(
            output.contains(&canonical.to_string_lossy().to_string()),
            "pwd no está en {}: {output:?}",
            canonical.display()
        );
        session.resize(30, 110).unwrap();
        session.write_input(b"exit 7\n").unwrap();
        let code = wait_for_exit(&rx, Duration::from_secs(5));
        assert_eq!(code, Some(Some(7)));
        drop(session);
        let deadline = Instant::now() + Duration::from_secs(2);
        while pid_alive(pid) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!pid_alive(pid), "la shell quedó viva tras exit");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn cerrar_termina_el_proceso_y_no_deja_huerfanos() {
        let dir = temp_dir("close");
        let (tx, _rx) = mpsc::channel();
        let mut session = PtySession::spawn_with_shell(
            &dir,
            12,
            60,
            Some("/bin/sh"),
            move |event| {
                let _ = tx.send(event);
            },
        )
        .unwrap();
        let pid = session.pid().expect("pid");
        session.write_input(b"sleep 30\n").unwrap();
        std::thread::sleep(Duration::from_millis(150));
        let started = Instant::now();
        session.close();
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "close tardó demasiado: {:?}",
            started.elapsed()
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        while pid_alive(pid) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!pid_alive(pid), "la shell seguía viva tras close");
        assert!(session.write_input(b"x").is_err());
        session.close();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn error_si_la_carpeta_no_existe() {
        let missing = std::env::temp_dir().join(format!(
            "opentemplates-terminal-missing-{}",
            uuid::Uuid::new_v4()
        ));
        let result = PtySession::spawn_with_shell(
            &missing,
            24,
            80,
            Some("/bin/sh"),
            |_| {},
        );
        assert!(result.is_err());
    }
}
