//! Descarga endurecida de catálogos remotos (MCP/plugins).
//!
//! Los catálogos se piden desde comandos Tauri con una URL que llega del
//! webview. Este módulo centraliza la política: solo `http(s)` sin credenciales,
//! sin seguir redirecciones, con timeout, tope real de bytes y rechazo de hosts
//! que resuelvan a loopback, rangos privados, link-local, multicast o
//! unspecified. Así un webview comprometido no puede usar el backend como proxy
//! hacia la LAN ni hacia metadatos cloud (`169.254.169.254`).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, ClientBuilder, Url};

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && (64..=127).contains(&b))
        || (a == 198 && (b == 18 || b == 19))
        || a >= 240)
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() {
        return false;
    }
    let segments = ip.segments();
    // fc00::/7 (unique local) y fe80::/10 (link-local).
    if (segments[0] & 0xfe00) == 0xfc00 || (segments[0] & 0xffc0) == 0xfe80 {
        return false;
    }
    // fec0::/10 (site-local, deprecado).
    if (segments[0] & 0xffc0) == 0xfec0 {
        return false;
    }
    // 2001:db8::/32 (documentación).
    if segments[0] == 0x2001 && segments[1] == 0x0db8 {
        return false;
    }
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }
    // ::a.b.c.d (IPv4-compatible, deprecado).
    if segments[..6] == [0, 0, 0, 0, 0, 0] {
        let v4 = Ipv4Addr::new(
            (segments[6] >> 8) as u8,
            segments[6] as u8,
            (segments[7] >> 8) as u8,
            segments[7] as u8,
        );
        return is_public_v4(v4);
    }
    // 2002:a.b.c.d::/48 (6to4).
    if segments[0] == 0x2002 {
        let v4 = Ipv4Addr::new(
            (segments[1] >> 8) as u8,
            segments[1] as u8,
            (segments[2] >> 8) as u8,
            segments[2] as u8,
        );
        return is_public_v4(v4);
    }
    true
}

/// `true` solo para IPs públicas enrutables por Internet.
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

fn is_local_domain(domain: &str) -> bool {
    let lower = domain.trim_end_matches('.').to_ascii_lowercase();
    lower == "localhost" || lower.ends_with(".localhost")
}

/// Rechaza hosts que son literalmente loopback/privados o `localhost`, sin DNS.
pub fn ensure_public_host_literal(host: &str) -> Result<(), String> {
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return Err("El host está vacío.".into());
    }
    if is_local_domain(trimmed) {
        return Err(format!("El host «{trimmed}» no es público."));
    }
    let stripped = trimmed.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = stripped.parse::<IpAddr>()
        && !is_public_ip(ip)
    {
        return Err(format!("El host «{trimmed}» no es una IP pública."));
    }
    Ok(())
}

fn host_of(url: &Url) -> Result<String, String> {
    let host = url.host_str().ok_or("La URL no tiene host.")?;
    Ok(host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string())
}

fn ensure_public_literal(url: &Url) -> Result<(), String> {
    ensure_public_host_literal(&host_of(url)?)
}

/// Parsea una URL `http(s)` sin credenciales, espacios ni controles.
pub fn parse_url(raw: &str) -> Result<Url, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("La URL está vacía.".into());
    }
    if value.starts_with('-') || value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("La URL no puede llevar espacios, control ni empezar por «-».".into());
    }
    let parsed = Url::parse(value).map_err(|_| format!("La URL «{value}» no es válida."))?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("La URL debe ser http(s).".into());
    }
    if parsed.host_str().unwrap_or_default().is_empty() {
        return Err("La URL no tiene host.".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("La URL no puede llevar usuario ni contraseña.".into());
    }
    Ok(parsed)
}

/// Normaliza una URL de fuente y rechaza hosts locales/privados literales.
pub fn normalize_url(raw: &str) -> Result<String, String> {
    let parsed = parse_url(raw)?;
    ensure_public_literal(&parsed)?;
    Ok(parsed.to_string())
}

/// Resuelve el host y exige que todas sus IPs sean públicas.
///
/// Devuelve los sockets ya validados para fijarlos en el cliente HTTP y que
/// `reqwest` no vuelva a resolver DNS al conectar (evita DNS rebinding).
fn resolve_public_addrs(url: &Url) -> Result<Vec<SocketAddr>, String> {
    ensure_public_literal(url)?;
    let host = host_of(url)?;
    let port = url
        .port_or_known_default()
        .ok_or("La URL no tiene un puerto válido.")?;
    if let Ok(ip) = host.parse::<IpAddr>() {
        if !is_public_ip(ip) {
            return Err(format!("El host «{host}» no es una IP pública."));
        }
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    let addrs: Vec<_> = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|_| format!("No se pudo resolver el host «{host}»."))?
        .collect();
    if addrs.is_empty() {
        return Err(format!("El host «{host}» no resolvió a ninguna IP."));
    }
    for addr in &addrs {
        let ip = addr.ip();
        if !is_public_ip(ip) {
            return Err(format!(
                "El host «{host}» resuelve a una IP no pública ({ip})."
            ));
        }
    }
    Ok(addrs)
}

/// Instala una sola vez el proveedor criptográfico de rustls. La feature
/// `rustls-no-provider` de reqwest (activada por el updater) lo exige al
/// construir cualquier cliente.
pub(crate) fn ensure_tls_provider() {
    static PROVIDER: std::sync::Once = std::sync::Once::new();
    PROVIDER.call_once(|| {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn client_builder(timeout: Duration) -> ClientBuilder {
    ensure_tls_provider();
    // Sin redirecciones: el host validado no puede cambiar a uno interno.
    Client::builder().timeout(timeout).redirect(Policy::none())
}

fn too_big_message(max_bytes: u64) -> String {
    let mb = (max_bytes / (1024 * 1024)).max(1);
    format!("La fuente pasa de {mb} MB.")
}

async fn fetch_parsed(
    client: &Client,
    parsed: &Url,
    display_url: &str,
    accept: &str,
    max_bytes: u64,
) -> Result<String, String> {
    let response = client
        .get(parsed.clone())
        .header(reqwest::header::ACCEPT, accept)
        .send()
        .await
        .map_err(|error| format!("No se pudo descargar {display_url}: {error}"))?;
    if response.status().is_redirection() {
        return Err(format!(
            "La fuente {display_url} respondió con una redirección; no se siguen redirecciones."
        ));
    }
    if !response.status().is_success() {
        return Err(format!(
            "La fuente respondió {} al descargar {display_url}.",
            response.status()
        ));
    }
    if let Some(length) = response.content_length()
        && length > max_bytes
    {
        return Err(too_big_message(max_bytes));
    }
    let mut response = response;
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("No se pudo leer la fuente {display_url}: {error}"))?
    {
        if body.len() as u64 + chunk.len() as u64 > max_bytes {
            return Err(too_big_message(max_bytes));
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|_| "La fuente no es texto UTF-8 válido.".to_string())
}

/// Descarga texto UTF-8 de una URL pública con timeout, sin redirecciones y
/// con tope de bytes aplicado mientras se lee el cuerpo.
pub async fn fetch_text(
    url: &str,
    accept: &str,
    max_bytes: u64,
    timeout: Duration,
) -> Result<String, String> {
    let parsed = parse_url(url)?;
    let host = host_of(&parsed)?;
    let resolve_url = parsed.clone();
    let addrs = tokio::task::spawn_blocking(move || resolve_public_addrs(&resolve_url))
        .await
        .map_err(|error| format!("No se pudo resolver el host «{host}»: {error}"))??;
    let mut builder = client_builder(timeout);
    if host.parse::<IpAddr>().is_err() {
        builder = builder.resolve_to_addrs(&host, &addrs);
    }
    let client = builder
        .build()
        .map_err(|error| format!("No se pudo preparar la descarga: {error}"))?;
    fetch_parsed(&client, &parsed, url, accept, max_bytes).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn serve_once(response: &'static [u8]) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buffer = [0u8; 1024];
                let _ = stream.read(&mut buffer);
                let _ = stream.write_all(response);
            }
        });
        (format!("http://{addr}/catalogo.json"), handle)
    }

    #[test]
    fn rechaza_ips_no_publicas_y_acepta_publicas() {
        for raw in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
        ] {
            let ip: IpAddr = raw.parse().unwrap();
            assert!(!is_public_ip(ip), "{raw} debería rechazarse");
        }
        for raw in [
            "8.8.8.8",
            "1.1.1.1",
            "93.184.216.34",
            "2606:4700:4700::1111",
        ] {
            let ip: IpAddr = raw.parse().unwrap();
            assert!(is_public_ip(ip), "{raw} debería aceptarse");
        }
    }

    #[test]
    fn normaliza_urls_http_sin_credenciales_ni_hosts_locales() {
        assert_eq!(
            normalize_url("https://example.com/catalogo.json").unwrap(),
            "https://example.com/catalogo.json"
        );
        assert!(normalize_url("https://user:pass@example.com/x.json").is_err());
        assert!(normalize_url("https://user@example.com/x.json").is_err());
        assert!(normalize_url("ftp://example.com/x.json").is_err());
        assert!(normalize_url("http://127.0.0.1/x.json").is_err());
        assert!(normalize_url("http://[::1]/x.json").is_err());
        assert!(normalize_url("http://localhost:8080/x.json").is_err());
        assert!(normalize_url("http://10.0.0.5/x.json").is_err());
        assert!(normalize_url("https://example.com/ con espacio").is_err());
        assert!(normalize_url(" -flag").is_err());
    }

    #[tokio::test]
    async fn fetch_rechaza_loopback_antes_de_conectar() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let error = fetch_text(
            &format!("http://127.0.0.1:{port}/catalogo.json"),
            "application/json",
            1024,
            Duration::from_secs(1),
        )
        .await
        .unwrap_err();
        assert!(error.contains("no es una IP pública"), "{error}");
        assert!(
            listener.accept().is_err(),
            "no debe haberse abierto conexión al loopback"
        );
    }

    #[tokio::test]
    async fn fetch_rechaza_redirecciones_sin_seguirlas() {
        let (url, server) = serve_once(
            b"HTTP/1.1 302 Found\r\nLocation: https://example.com/x.json\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        let client = client_builder(Duration::from_secs(2)).build().unwrap();
        let parsed = Url::parse(&url).unwrap();
        let error = fetch_parsed(&client, &parsed, &url, "application/json", 1024)
            .await
            .unwrap_err();
        assert!(error.contains("redirección"), "{error}");
        server.join().unwrap();
    }

    #[tokio::test]
    async fn fetch_corta_por_tope_de_bytes() {
        let (url, server) = serve_once(
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n0123456789",
        );
        let client = client_builder(Duration::from_secs(2)).build().unwrap();
        let parsed = Url::parse(&url).unwrap();
        let error = fetch_parsed(&client, &parsed, &url, "application/json", 5)
            .await
            .unwrap_err();
        assert!(error.contains("pasa de"), "{error}");
        server.join().unwrap();
    }

    #[tokio::test]
    async fn fetch_lee_cuerpo_dentro_del_tope() {
        let (url, server) =
            serve_once(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhola!");
        let client = client_builder(Duration::from_secs(2)).build().unwrap();
        let parsed = Url::parse(&url).unwrap();
        assert_eq!(
            fetch_parsed(&client, &parsed, &url, "application/json", 5)
                .await
                .unwrap(),
            "hola!"
        );
        server.join().unwrap();
    }
}
