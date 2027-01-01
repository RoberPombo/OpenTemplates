//! Comprobación de nuevas releases en GitHub y descarga del instalador.
//!
//! Al arrancar se consulta `releases/latest`; si la versión publicada es mayor
//! que la compilada, la UI muestra un aviso con la opción de descargar el
//! instalador de la plataforma y lanzarlo. Los fallos de red son silenciosos
//! en la comprobación automática y visibles solo al pulsar «Buscar
//! actualizaciones».

use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, Url};
use serde_json::Value;

pub const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/RoberPombo/OpenTemplates/releases/latest";
const MAX_RELEASE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_ASSET_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub html_url: String,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub notes: String,
    pub html_url: String,
    pub asset: ReleaseAsset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    LinuxDeb,
    MacDmg,
    WindowsSetup,
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn current_platform() -> Platform {
    #[cfg(target_os = "macos")]
    {
        Platform::MacDmg
    }
    #[cfg(target_os = "windows")]
    {
        Platform::WindowsSetup
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Platform::LinuxDeb
    }
}

/// Parsea el JSON de una release de GitHub. Ignora prereleases solo en la
/// selección de endpoint; aquí se limita a extraer los campos necesarios.
pub fn parse_release(body: &str) -> Result<Release, String> {
    let value: Value = serde_json::from_str(body)
        .map_err(|error| format!("La respuesta de la release no es JSON válido: {error}"))?;
    let tag = value
        .get("tag_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| "La release no tiene tag_name.".to_string())?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if version.is_empty() {
        return Err("La release tiene un tag sin versión.".into());
    }
    let notes = value
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let html_url = value
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let assets = value
        .get("assets")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let name = item.get("name")?.as_str()?.trim();
                    let download_url = item.get("browser_download_url")?.as_str()?.trim();
                    if name.is_empty() || download_url.is_empty() {
                        return None;
                    }
                    let size = item.get("size").and_then(Value::as_u64).unwrap_or(0);
                    Some(ReleaseAsset {
                        name: name.to_string(),
                        download_url: download_url.to_string(),
                        size,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(Release {
        version,
        notes,
        html_url,
        assets,
    })
}

fn parse_version(raw: &str) -> Option<Vec<u64>> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core
        .split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if parts.is_empty() {
        return None;
    }
    while parts.len() < 3 {
        parts.push(0);
    }
    Some(parts)
}

/// `true` solo si ambas versiones son numéricas y `candidate` es mayor.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

fn platform_hint(platform: Platform, arch: &str) -> (&'static str, &'static str) {
    let arch = arch.to_ascii_lowercase();
    match platform {
        Platform::LinuxDeb => (
            ".deb",
            match arch.as_str() {
                "x86_64" | "amd64" => "amd64",
                "aarch64" | "arm64" => "arm64",
                "arm" | "armv7l" => "armhf",
                _ => "",
            },
        ),
        Platform::MacDmg => (
            ".dmg",
            match arch.as_str() {
                "aarch64" | "arm64" => "arm64",
                "x86_64" | "x64" => "x86_64",
                _ => "",
            },
        ),
        Platform::WindowsSetup => (
            "_setup.exe",
            match arch.as_str() {
                "x86_64" | "amd64" | "x64" => "x64",
                "aarch64" | "arm64" => "arm64",
                "x86" | "i686" => "x86",
                _ => "",
            },
        ),
    }
}

/// Elige el instalador de la release para la plataforma y arquitectura. Si no
/// hay coincidencia exacta de arquitectura usa el primer asset con el sufijo
/// esperado.
pub fn select_asset<'a>(
    release: &'a Release,
    platform: Platform,
    arch: &str,
) -> Option<&'a ReleaseAsset> {
    let (suffix, hint) = platform_hint(platform, arch);
    let matches = release
        .assets
        .iter()
        .filter(|asset| asset.name.to_ascii_lowercase().ends_with(suffix))
        .collect::<Vec<_>>();
    if hint.is_empty() {
        return matches.first().copied();
    }
    matches
        .iter()
        .find(|asset| asset.name.to_ascii_lowercase().contains(hint))
        .or_else(|| matches.first())
        .copied()
}

pub fn update_from_release(
    release: &Release,
    current: &str,
    platform: Platform,
    arch: &str,
) -> Result<Option<UpdateInfo>, String> {
    if !is_newer(&release.version, current) {
        return Ok(None);
    }
    let asset = select_asset(release, platform, arch).ok_or_else(|| {
        format!(
            "La release {} no tiene instalador para esta plataforma.",
            release.version
        )
    })?;
    Ok(Some(UpdateInfo {
        version: release.version.clone(),
        current_version: current.to_string(),
        notes: release.notes.clone(),
        html_url: release.html_url.clone(),
        asset: asset.clone(),
    }))
}

fn http_client(timeout: Duration) -> Result<Client, String> {
    crate::core::catalog_http::ensure_tls_provider();
    Client::builder()
        .timeout(timeout)
        .redirect(Policy::limited(10))
        .user_agent(format!("OpenTemplates/{}", current_version()))
        .build()
        .map_err(|error| format!("No se pudo preparar la conexión: {error}"))
}

fn validate_download_url(raw: &str) -> Result<Url, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("La URL de descarga está vacía.".into());
    }
    let url =
        Url::parse(value).map_err(|_| format!("La URL de descarga «{value}» no es válida."))?;
    if url.scheme() != "https" {
        return Err("La descarga debe usar HTTPS.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("La URL de descarga no puede llevar credenciales.".into());
    }
    let host = url
        .host_str()
        .ok_or_else(|| "La URL de descarga no tiene host.".to_string())?
        .to_ascii_lowercase();
    let allowed = host == "github.com"
        || host.ends_with(".github.com")
        || host == "githubusercontent.com"
        || host.ends_with(".githubusercontent.com");
    if !allowed {
        return Err(format!(
            "La URL de descarga apunta a un host no permitido: «{host}»."
        ));
    }
    Ok(url)
}

fn sanitize_file_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.chars().any(|ch| ch.is_control())
    {
        return Err(format!("Nombre de instalador no válido: «{raw}»."));
    }
    Ok(name.to_string())
}

async fn read_limited(mut response: reqwest::Response, max_bytes: u64) -> Result<Vec<u8>, String> {
    if let Some(length) = response.content_length()
        && length > max_bytes
    {
        return Err(format!(
            "La descarga supera el máximo permitido ({} MB).",
            max_bytes / (1024 * 1024)
        ));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("No se pudo leer la descarga: {error}"))?
    {
        if body.len() as u64 + chunk.len() as u64 > max_bytes {
            return Err(format!(
                "La descarga supera el máximo permitido ({} MB).",
                max_bytes / (1024 * 1024)
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn fetch_latest_release() -> Result<Release, String> {
    let client = http_client(Duration::from_secs(15))?;
    let response = client
        .get(LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(|error| format!("No se pudo consultar la última release: {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "GitHub respondió {} al consultar la última release.",
            response.status()
        ));
    }
    let body = read_limited(response, MAX_RELEASE_BYTES).await?;
    let text = String::from_utf8(body)
        .map_err(|_| "La respuesta de la release no es UTF-8 válido.".to_string())?;
    parse_release(&text)
}

/// Consulta la última release publicada y devuelve la actualización si es más
/// nueva y tiene instalador para esta plataforma. `Ok(None)` si ya está al día.
pub async fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let release = fetch_latest_release().await?;
    update_from_release(
        &release,
        current_version(),
        current_platform(),
        std::env::consts::ARCH,
    )
}

/// Descarga el instalador de la actualización a una carpeta temporal y lo
/// lanza con el instalador del sistema.
pub async fn download_and_launch(info: &UpdateInfo) -> Result<PathBuf, String> {
    let url = validate_download_url(&info.asset.download_url)?;
    let name = sanitize_file_name(&info.asset.name)?;
    let dir = std::env::temp_dir().join("opentemplates-updates");
    tokio::task::spawn_blocking({
        let dir = dir.clone();
        move || std::fs::create_dir_all(&dir)
    })
    .await
    .map_err(|error| format!("No se pudo preparar la carpeta de descarga: {error}"))?
    .map_err(|error| format!("No se pudo crear {}: {error}", dir.display()))?;

    let client = http_client(Duration::from_secs(300))?;
    let response = client
        .get(url)
        .header("Accept", "application/octet-stream")
        .send()
        .await
        .map_err(|error| format!("No se pudo descargar el instalador: {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "La descarga del instalador respondió {}.",
            response.status()
        ));
    }
    let bytes = read_limited(response, MAX_ASSET_BYTES).await?;
    let destination = dir.join(&name);
    tokio::task::spawn_blocking({
        let destination = destination.clone();
        move || std::fs::write(&destination, bytes)
    })
    .await
    .map_err(|error| format!("No se pudo guardar el instalador: {error}"))?
    .map_err(|error| format!("No se pudo escribir {}: {error}", destination.display()))?;

    launch_installer(&destination)?;
    Ok(destination)
}

fn wait_detached(mut child: std::process::Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

#[cfg(target_os = "linux")]
fn launch_installer(path: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let child = Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("No se pudo lanzar el instalador (xdg-open): {error}"))?;
    wait_detached(child);
    Ok(())
}

#[cfg(target_os = "macos")]
fn launch_installer(path: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let child = Command::new("open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("No se pudo abrir el instalador: {error}"))?;
    wait_detached(child);
    Ok(())
}

#[cfg(target_os = "windows")]
fn launch_installer(path: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let child = Command::new(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("No se pudo lanzar el instalador: {error}"))?;
    wait_detached(child);
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn launch_installer(_path: &Path) -> Result<(), String> {
    Err("No hay lanzador de instaladores para esta plataforma.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release_json() -> &'static str {
        r#"{
            "tag_name": "v0.3.0",
            "body": "  Notas de la versión  ",
            "html_url": "https://github.com/RoberPombo/OpenTemplates/releases/tag/v0.3.0",
            "assets": [
                {"name": "opentemplates_0.3.0_amd64.deb", "browser_download_url": "https://github.com/RoberPombo/OpenTemplates/releases/download/v0.3.0/opentemplates_0.3.0_amd64.deb", "size": 123},
                {"name": "opentemplates_0.3.0_arm64.deb", "browser_download_url": "https://github.com/RoberPombo/OpenTemplates/releases/download/v0.3.0/opentemplates_0.3.0_arm64.deb", "size": 124},
                {"name": "OpenTemplates_0.3.0_macos_aarch64.dmg", "browser_download_url": "https://github.com/RoberPombo/OpenTemplates/releases/download/v0.3.0/OpenTemplates_0.3.0_macos_aarch64.dmg", "size": 125},
                {"name": "OpenTemplates_0.3.0_windows_x64_setup.exe", "browser_download_url": "https://github.com/RoberPombo/OpenTemplates/releases/download/v0.3.0/OpenTemplates_0.3.0_windows_x64_setup.exe", "size": 126}
            ]
        }"#
    }

    #[test]
    fn parsea_release_y_quita_la_v_del_tag() {
        let release = parse_release(release_json()).unwrap();
        assert_eq!(release.version, "0.3.0");
        assert_eq!(release.notes, "Notas de la versión");
        assert_eq!(release.assets.len(), 4);
        assert_eq!(release.assets[0].size, 123);
    }

    #[test]
    fn rechaza_json_sin_tag_name() {
        assert!(parse_release(r#"{"assets": []}"#).is_err());
        assert!(parse_release("no es json").is_err());
        assert!(parse_release(r#"{"tag_name": "v"}"#).is_err());
    }

    #[test]
    fn compara_versiones_numericas() {
        assert!(is_newer("0.3.0", "0.2.4"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("0.2.5", "0.2.4"));
        assert!(!is_newer("0.2.4", "0.2.4"));
        assert!(!is_newer("0.2.3", "0.2.4"));
        assert!(!is_newer("v0.2.4", "0.2.4"));
        assert!(!is_newer("basura", "0.2.4"));
        assert!(!is_newer("0.3.0", "basura"));
    }

    #[test]
    fn elige_el_asset_de_la_plataforma_y_arquitectura() {
        let release = parse_release(release_json()).unwrap();
        assert_eq!(
            select_asset(&release, Platform::LinuxDeb, "x86_64")
                .unwrap()
                .name,
            "opentemplates_0.3.0_amd64.deb"
        );
        assert_eq!(
            select_asset(&release, Platform::LinuxDeb, "aarch64")
                .unwrap()
                .name,
            "opentemplates_0.3.0_arm64.deb"
        );
        assert_eq!(
            select_asset(&release, Platform::MacDmg, "aarch64")
                .unwrap()
                .name,
            "OpenTemplates_0.3.0_macos_aarch64.dmg"
        );
        assert_eq!(
            select_asset(&release, Platform::WindowsSetup, "x86_64")
                .unwrap()
                .name,
            "OpenTemplates_0.3.0_windows_x64_setup.exe"
        );
        // Arquitectura desconocida: cae al primer asset con el sufijo correcto.
        assert_eq!(
            select_asset(&release, Platform::LinuxDeb, "riscv64")
                .unwrap()
                .name,
            "opentemplates_0.3.0_amd64.deb"
        );
    }

    #[test]
    fn sin_asset_compatible_no_hay_actualizacion_instalable() {
        let release = parse_release(
            r#"{"tag_name": "v0.3.0", "assets": [{"name": "otro.zip", "browser_download_url": "https://github.com/a/b.zip"}]}"#,
        )
        .unwrap();
        assert!(update_from_release(&release, "0.2.4", Platform::LinuxDeb, "x86_64").is_err());
        assert!(
            update_from_release(&release, "0.3.0", Platform::LinuxDeb, "x86_64")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn construye_update_info_si_la_version_es_mayor() {
        let release = parse_release(release_json()).unwrap();
        let info = update_from_release(&release, "0.2.4", Platform::LinuxDeb, "x86_64")
            .unwrap()
            .unwrap();
        assert_eq!(info.version, "0.3.0");
        assert_eq!(info.current_version, "0.2.4");
        assert_eq!(info.asset.name, "opentemplates_0.3.0_amd64.deb");
        assert_eq!(info.notes, "Notas de la versión");
    }

    #[test]
    fn valida_url_de_descarga_y_nombre_de_fichero() {
        assert!(
            validate_download_url(
                "https://github.com/RoberPombo/OpenTemplates/releases/download/v0.3.0/app.deb"
            )
            .is_ok()
        );
        assert!(validate_download_url("http://github.com/a/app.deb").is_err());
        assert!(validate_download_url("https://evil.example/app.deb").is_err());
        assert!(validate_download_url("https://user@github.com/app.deb").is_err());
        assert_eq!(sanitize_file_name("app.deb").unwrap(), "app.deb");
        assert!(sanitize_file_name("../app.deb").is_err());
        assert!(sanitize_file_name("dir/app.deb").is_err());
        assert!(sanitize_file_name("dir\\app.deb").is_err());
        assert!(sanitize_file_name("").is_err());
    }
}
