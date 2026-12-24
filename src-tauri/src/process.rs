use std::io::Read;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// Salida completa de un proceso externo.
#[derive(Debug)]
pub struct Output {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Ejecuta un proceso con stdout/stderr leídos en paralelo y un timeout duro.
/// Sin shell: los argumentos llegan como array, también los datos del usuario.
pub fn execute(mut command: Command, label: &str, timeout: Duration) -> Result<Output, String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|e| format!("No se pudo ejecutar {label}: {e}"))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stdout_reader = stdout.map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let _ = pipe.read_to_end(&mut buffer);
            buffer
        })
    });
    let stderr_reader = stderr.map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let _ = pipe.read_to_end(&mut buffer);
            buffer
        })
    });

    let started = Instant::now();
    // La biblioteca estándar no tiene `wait_timeout` portable: se sondea con
    // espera creciente para no despertar el hilo cada 20 ms en procesos cortos.
    let mut wait = Duration::from_millis(1);
    const MAX_WAIT: Duration = Duration::from_millis(20);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "{label} tardó más de {} s y se canceló",
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(wait);
                wait = (wait * 2).min(MAX_WAIT);
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("No se pudo esperar a {label}: {error}"));
            }
        }
    };

    let stdout = stdout_reader
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let stderr = stderr_reader
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn captura_stdout_stderr_y_codigo_de_salida() {
        let mut command = Command::new("sh");
        command.args(["-c", "printf hola; printf oops >&2; exit 3"]);
        let output = execute(command, "sh", Duration::from_secs(5)).unwrap();
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(output.stdout, b"hola");
        assert_eq!(output.stderr, b"oops");
    }

    #[test]
    fn corta_un_proceso_que_supera_el_timeout() {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 5"]);
        let error = execute(command, "sleep", Duration::from_millis(50)).unwrap_err();
        assert!(error.contains("se canceló"), "{error}");
    }
}
