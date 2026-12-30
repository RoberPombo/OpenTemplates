//! Comandos de preview: sonda, navegador externo y proxy del selector.

use crate::core::preview::{self, PreviewProbe};
use crate::core::preview_proxy::{self, PreviewProxySession};
use crate::core::state::AppState;

/// Comprueba la URL del preview desde Rust, sin CORS ni DOM del webview.
pub fn preview_probe(url: String) -> PreviewProbe {
    preview::probe(&url)
}

/// Abre una URL http(s) en el navegador externo del sistema.
pub fn open_external(url: String) -> Result<(), String> {
    preview::open_external(&url)
}

/// Arranca el proxy propio del preview para el selector de elemento.
///
/// Solo invocable por el webview de la app (no hay capability remota).
/// `start_proxy` valida upstream (loopback, sin credenciales), `app_origin`
/// (lista blanca) y devuelve una sesión con token aleatorio obligatorio en el
/// listener. No hay ticket interno: se creaba y consumía en esta misma llamada
/// sin consumidor externo, así que era ceremonia sin garantía real.
pub fn preview_proxy_start(
    state: &AppState,
    url: String,
    app_origin: String,
) -> Result<PreviewProxySession, String> {
    let proxy = preview_proxy::start_proxy(&url, &app_origin)?;
    let session = proxy.session();
    let token = session.token.clone();
    state
        .preview_proxies
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .insert(token, proxy);
    Ok(session)
}

/// Para el proxy de preview, cierra el listener y limpia. Idempotente.
pub fn preview_proxy_stop(state: &AppState, token: String) -> Result<(), String> {
    let proxy = state
        .preview_proxies
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?
        .remove(&token);
    if let Some(proxy) = proxy {
        proxy.stop();
    }
    Ok(())
}
