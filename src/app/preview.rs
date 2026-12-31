//! Preview y media de la UI Slint: mapeo del sondeo, proxy y carga de
//! imágenes locales o remotas para pintarlas con `Image`.
//!
//! Slint no incrusta un motor web. El panel usa `preview_probe` para el estado,
//! `open_external` para abrir la página, y `preview_proxy_start/stop` para la
//! sesión de proxy con token y selector. Las imágenes se decodifican en Rust
//! (PNG/JPEG) y se pasan a Slint como píxeles RGBA.

use std::io::Cursor;
use std::path::PathBuf;
use std::time::Duration;

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use crate::core::catalog_http;
use crate::core::domain::preview::{describe_preview_probe, normalize_preview_url};
use crate::core::domain::shared::format::format_bytes;
use crate::core::preview::PreviewProbe;

pub use crate::core::domain::preview::DEFAULT_PREVIEW_URL;

pub const MAX_MEDIA_BYTES: u64 = 8 * 1024 * 1024;
pub const MAX_MEDIA_DIMENSION: u32 = 1600;
pub const MAX_MEDIA_PIXELS: u64 = 64_000_000;
pub const DEFAULT_APP_ORIGIN: &str = "tauri://localhost";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeView {
    pub ready: bool,
    pub message: String,
    pub warning: String,
}

pub fn probe_view(probe: &PreviewProbe) -> ProbeView {
    let state = describe_preview_probe(probe);
    let warning = if probe.frame_blocked {
        "El servidor prohíbe embeber la página (X-Frame-Options o frame-ancestors). Ábrela con «Abrir» o inicia el proxy."
            .to_string()
    } else if probe.ok && !probe.verified {
        "HTTPS: solo se comprobó que el puerto acepta conexión, sin inspeccionar el certificado."
            .to_string()
    } else {
        String::new()
    };
    ProbeView {
        ready: state.status == "ready",
        message: state.message,
        warning,
    }
}

pub fn normalize_url(raw: &str) -> Result<String, String> {
    normalize_preview_url(raw)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaLocation {
    Local(PathBuf),
    Remote(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedMedia {
    pub width: u32,
    pub height: u32,
    pub original_width: u32,
    pub original_height: u32,
    pub bytes: usize,
    pub mime: &'static str,
    pub source_kind: &'static str,
    pub rgba: Vec<u8>,
}

impl DecodedMedia {
    pub fn meta(&self) -> String {
        let dimensions = if self.width != self.original_width || self.height != self.original_height {
            format!(
                "{}×{} px (mostrada {}×{})",
                self.original_width, self.original_height, self.width, self.height
            )
        } else {
            format!("{}×{} px", self.width, self.height)
        };
        format!(
            "{} · {} · {} · {}",
            self.mime,
            dimensions,
            format_bytes(self.bytes as f64),
            self.source_kind
        )
    }
}

/// Interpreta la fuente de media: ruta local o URL http(s) sin credenciales.
pub fn parse_media_source(raw: &str) -> Result<MediaLocation, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("Escribe una ruta local o una URL http(s) de imagen.".into());
    }
    if value.starts_with("http://") || value.starts_with("https://") {
        let parsed = catalog_http::parse_url(value)?;
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err("La URL no puede incluir usuario ni contraseña.".into());
        }
        return Ok(MediaLocation::Remote(parsed.to_string()));
    }
    if let Some(rest) = value.strip_prefix("file://") {
        if rest.is_empty() {
            return Err("La ruta del archivo está vacía.".into());
        }
        return Ok(MediaLocation::Local(PathBuf::from(rest)));
    }
    if value.contains("://") {
        return Err("Solo se admiten rutas locales o URLs http(s).".into());
    }
    Ok(MediaLocation::Local(PathBuf::from(value)))
}

async fn read_bytes(location: MediaLocation) -> Result<(Vec<u8>, &'static str), String> {
    match location {
        MediaLocation::Local(path) => {
            let bytes = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
                let metadata = std::fs::metadata(&path)
                    .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
                if !metadata.is_file() {
                    return Err(format!("La ruta no es un archivo: {}", path.display()));
                }
                if metadata.len() > MAX_MEDIA_BYTES {
                    return Err(format!(
                        "La imagen pasa de {} MB.",
                        MAX_MEDIA_BYTES / (1024 * 1024)
                    ));
                }
                std::fs::read(&path)
                    .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))
            })
            .await
            .map_err(|error| format!("No se pudo leer la imagen: {error}"))??;
            Ok((bytes, "local"))
        }
        MediaLocation::Remote(url) => {
            let bytes = fetch_remote(&url).await?;
            Ok((bytes, "remota"))
        }
    }
}

async fn fetch_remote(url: &str) -> Result<Vec<u8>, String> {
    catalog_http::ensure_tls_provider();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| format!("No se pudo preparar la descarga: {error}"))?;
    let mut response = client
        .get(url)
        .header(reqwest::header::ACCEPT, "image/png, image/jpeg")
        .send()
        .await
        .map_err(|error| format!("No se pudo descargar {url}: {error}"))?;
    if response.status().is_redirection() {
        return Err(
            "La imagen respondió con una redirección; no se siguen redirecciones al cargar media."
                .into(),
        );
    }
    if !response.status().is_success() {
        return Err(format!(
            "La imagen respondió {} al descargar {url}.",
            response.status()
        ));
    }
    if let Some(length) = response.content_length()
        && length > MAX_MEDIA_BYTES
    {
        return Err(format!(
            "La imagen pasa de {} MB.",
            MAX_MEDIA_BYTES / (1024 * 1024)
        ));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("No se pudo leer la imagen {url}: {error}"))?
    {
        if body.len() as u64 + chunk.len() as u64 > MAX_MEDIA_BYTES {
            return Err(format!(
                "La imagen pasa de {} MB.",
                MAX_MEDIA_BYTES / (1024 * 1024)
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn decode_media(bytes: Vec<u8>, source_kind: &'static str) -> Result<DecodedMedia, String> {
    let format = image::guess_format(&bytes)
        .map_err(|_| "No se pudo reconocer el formato de la imagen.".to_string())?;
    let mime = match format {
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::Jpeg => "image/jpeg",
        _ => return Err("Formato no soportado: usa PNG o JPEG.".into()),
    };
    let (original_width, original_height) =
        image::ImageReader::with_format(Cursor::new(&bytes), format)
            .into_dimensions()
            .map_err(|error| format!("No se pudo leer la imagen: {error}"))?;
    if original_width == 0 || original_height == 0 {
        return Err("La imagen no tiene dimensiones válidas.".into());
    }
    if u64::from(original_width) * u64::from(original_height) > MAX_MEDIA_PIXELS {
        return Err("La imagen es demasiado grande para mostrarla.".into());
    }
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| format!("No se pudo decodificar la imagen: {error}"))?;
    let display = if original_width > MAX_MEDIA_DIMENSION || original_height > MAX_MEDIA_DIMENSION
    {
        decoded.thumbnail(MAX_MEDIA_DIMENSION, MAX_MEDIA_DIMENSION)
    } else {
        decoded
    };
    let rgba = display.to_rgba8();
    let width = rgba.width();
    let height = rgba.height();
    Ok(DecodedMedia {
        width,
        height,
        original_width,
        original_height,
        bytes: bytes.len(),
        mime,
        source_kind,
        rgba: rgba.into_raw(),
    })
}

/// Carga y decodifica una imagen local o remota, respetando timeout y tope de
/// tamaño. La conversión a `slint::Image` se hace en el hilo de UI.
pub async fn load_media(raw: &str) -> Result<DecodedMedia, String> {
    let location = parse_media_source(raw)?;
    let (bytes, source_kind) = read_bytes(location).await?;
    tokio::task::spawn_blocking(move || decode_media(bytes, source_kind))
        .await
        .map_err(|error| format!("No se pudo decodificar la imagen: {error}"))?
}

/// Convierte la imagen decodificada en un `Image` de Slint. Debe llamarse en
/// el hilo de UI.
pub fn to_slint_image(media: &DecodedMedia) -> Image {
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(media.width, media.height);
    buffer.make_mut_bytes().copy_from_slice(&media.rgba);
    Image::from_rgba8(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use crate::core::commands::preview as preview_commands;
    use crate::core::state::AppState;

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "opentemplates-preview-ui-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]));
        let mut bytes = Vec::new();
        img.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    fn serve_once(response: Vec<u8>) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buffer = [0u8; 2048];
                let _ = stream.read(&mut buffer);
                let _ = stream.write_all(&response);
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), handle)
    }

    fn probe(ok: bool, status: Option<u16>, error: Option<&str>) -> PreviewProbe {
        PreviewProbe {
            ok,
            status,
            title: Some("Demo".into()),
            error: error.map(str::to_string),
            frame_blocked: false,
            verified: true,
        }
    }

    #[test]
    fn mapea_sondeo_listo_error_y_marco_bloqueado() {
        let view = probe_view(&probe(true, Some(200), None));
        assert!(view.ready);
        assert_eq!(view.message, "HTTP 200 · «Demo»");
        assert!(view.warning.is_empty());

        let mut blocked = probe(true, Some(200), None);
        blocked.frame_blocked = true;
        let view = probe_view(&blocked);
        assert!(view.ready);
        assert!(view.warning.contains("prohíbe embeber"));

        let failed = probe_view(&probe(false, None, Some("Conexión rechazada")));
        assert!(!failed.ready);
        assert_eq!(failed.message, "Conexión rechazada");
    }

    #[tokio::test]
    async fn sonda_servidor_local_y_detecta_marco_bloqueado() {
        let body = "<html><head><title>Mi app</title></head><body>hola</body></html>";
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nX-Frame-Options: DENY\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let (url, handle) = serve_once(response.into_bytes());
        let result = tokio::task::spawn_blocking(move || preview_commands::preview_probe(url))
            .await
            .unwrap();
        handle.join().unwrap();
        assert!(result.ok);
        assert_eq!(result.status, Some(200));
        assert_eq!(result.title.as_deref(), Some("Mi app"));
        assert!(result.frame_blocked);
        let view = probe_view(&result);
        assert!(view.ready);
        assert!(view.warning.contains("X-Frame-Options"));
    }

    #[test]
    fn proxy_arranca_guarda_token_y_se_detiene() {
        let root = temp_root("proxy");
        let state = AppState::load(root.join("data"));
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            // `start_proxy` hace una conexión de comprobación temprana.
            let _ = listener.accept();
        });
        let url = format!("http://127.0.0.1:{port}/");
        let session =
            preview_commands::preview_proxy_start(&state, url, "tauri://localhost".into())
                .unwrap();
        handle.join().unwrap();

        assert!(!session.token.is_empty());
        assert!(session.base_url.contains("/__ot__/t/"));
        assert!(session.base_url.contains(&session.token));
        assert!(session.proxy_origin.starts_with("http://127.0.0.1:"));
        assert!(!session.nonce.is_empty());
        assert!(state.preview_proxies.lock().unwrap().contains_key(&session.token));

        preview_commands::preview_proxy_stop(&state, session.token.clone()).unwrap();
        assert!(state.preview_proxies.lock().unwrap().is_empty());
        // Detener otra vez es idempotente.
        preview_commands::preview_proxy_stop(&state, session.token).unwrap();

        // Host fuera de loopback o origen no permitido se rechazan sin sesión.
        assert!(
            preview_commands::preview_proxy_start(
                &state,
                "http://example.com".into(),
                "tauri://localhost".into()
            )
            .is_err()
        );
        assert!(
            preview_commands::preview_proxy_start(
                &state,
                "http://127.0.0.1:9".into(),
                "http://evil.example".into()
            )
            .is_err()
        );
        assert!(state.preview_proxies.lock().unwrap().is_empty());
        drop(state);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn carga_imagen_local_y_convierte_a_image_de_slint() {
        let root = temp_root("media-local");
        let path = root.join("foto.png");
        std::fs::write(&path, png_bytes(3, 2)).unwrap();
        let media = load_media(&path.to_string_lossy()).await.unwrap();
        assert_eq!(media.mime, "image/png");
        assert_eq!(media.width, 3);
        assert_eq!(media.height, 2);
        assert_eq!(media.original_width, 3);
        assert_eq!(media.original_height, 2);
        assert_eq!(media.rgba.len(), 3 * 2 * 4);
        assert_eq!(&media.rgba[..4], &[10, 20, 30, 255]);
        assert_eq!(media.source_kind, "local");
        assert!(media.meta().contains("image/png"));
        assert!(media.meta().contains("3×2 px"));
        assert!(media.meta().contains("local"));

        let image = to_slint_image(&media);
        assert_eq!(image.size().width, 3);
        assert_eq!(image.size().height, 2);

        assert!(load_media("").await.unwrap_err().contains("ruta local"));
        assert!(
            load_media(root.join("no-existe.png").to_string_lossy().as_ref())
                .await
                .unwrap_err()
                .contains("No se pudo leer")
        );
        std::fs::write(root.join("texto.png"), b"no es una imagen").unwrap();
        assert!(
            load_media(root.join("texto.png").to_string_lossy().as_ref())
                .await
                .unwrap_err()
                .contains("formato")
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn carga_imagen_remota_desde_servidor_local() {
        let png = png_bytes(2, 2);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            png.len()
        );
        let mut raw = response.into_bytes();
        raw.extend_from_slice(&png);
        let (url, handle) = serve_once(raw);
        let media = load_media(&format!("{url}/imagen.png")).await.unwrap();
        handle.join().unwrap();
        assert_eq!(media.mime, "image/png");
        assert_eq!(media.width, 2);
        assert_eq!(media.source_kind, "remota");
        assert!(media.meta().contains("remota"));

        let not_found = b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec();
        let (url, handle) = serve_once(not_found);
        let error = load_media(&format!("{url}/no.png")).await.unwrap_err();
        handle.join().unwrap();
        assert!(error.contains("404"), "{error}");
    }

    #[tokio::test]
    async fn redimensiona_imagen_grande_para_la_vista() {
        let root = temp_root("media-grande");
        let path = root.join("grande.png");
        std::fs::write(&path, png_bytes(MAX_MEDIA_DIMENSION + 10, 10)).unwrap();
        let media = load_media(&path.to_string_lossy()).await.unwrap();
        assert_eq!(media.original_width, MAX_MEDIA_DIMENSION + 10);
        assert!(media.width <= MAX_MEDIA_DIMENSION);
        assert_eq!(media.height, 10);
        assert!(media.meta().contains("mostrada"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
