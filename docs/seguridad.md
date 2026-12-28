# Estado de seguridad

Revisión aplicada sobre el repo de OpenTemplates. Lo que depende de una persona
(tokens, claves, settings) queda marcado abajo.

## Aplicado

| Medida | Dónde |
| --- | --- |
| `main` y `develop` solo por PR, sin force-push ni borrado, tampoco para admins | rulesets `PR obligatoria en main y develop` y `No borrar main ni develop` |
| `develop` como rama por defecto | settings del repo |
| Auto-borrado de ramas head desactivado | settings del repo (`delete_branch_on_merge=false`) |
| Secret scanning + push protection | settings del repo |
| Dependabot alerts y security updates | settings del repo |
| Dependabot semanal (npm, cargo, actions) con cooldown de 7 días | `.github/dependabot.yml` |
| Dependencias npm exactas | `.npmrc`, `package.json` |
| Lockfile de Rust commiteado (`Cargo.lock`) | `src-tauri/Cargo.lock` |
| CI con `--frozen-lockfile` y `cargo test --locked` | `pr-check.yml` |
| `persist-credentials: false` en todos los checkouts | workflows |
| `permissions:` mínimos por workflow | workflows |
| Acciones de terceros pinneadas por SHA | workflows |
| CodeQL (JS/TS y Rust, `security-extended`) | `codeql.yml` |
| CodeQL como check obligatorio y bloqueo de alertas (`Analyze (javascript-typescript)` y `Analyze (rust)`, CodeQL `errors_and_warnings` / `high_or_higher`) | ruleset `Checks en verde en main y develop` |
| Auditoría semanal npm + cargo con `cargo-audit` fijado a `0.23.0` | `security-audit.yml` |
| `cargo-deny` (advisories, licencias, bans, fuentes) y `pnpm audit` en cada PR | `src-tauri/deny.toml`, `pr-check.yml` |
| Rust `clippy --all-targets -- -D warnings` en cada PR | `pr-check.yml` |
| `gitleaks` en pre-commit local (si el binario está instalado) | `.githooks/pre-commit` |
| Updater firmado con clave fuera del repo | `tauri.conf.json`, entorno `release` |
| Secretos de firma solo legibles desde tags `v*.*.*` | entorno `release` + `tauri-release.yml` |
| `Cargo.lock` sincronizado en el PR de release | `release-please.yml` |
| PR de sync `main -> develop` abierto con el PAT de release-please | `sync-develop.yml` |
| `GITHUB_TOKEN` sin permiso para crear PRs | settings de Actions |
| Releases en draft, publicadas tras comprobar duplicados | `tauri-release.yml` |
| Política de reporte y rotación de claves | `SECURITY.md` |
| `frame-src` del preview acotado a `http://localhost:* http://127.0.0.1:*` | `src-tauri/tauri.conf.json` |
| `preview_probe` solo alcanza loopback; artefactos con tope de 1 MiB | `src-tauri/src/preview.rs`, `src-tauri/src/artifacts.rs` |
| Tauri 2.13.0 con gtk-rs 0.19/`glib 0.22.11` (cierra RUSTSEC-2024-0429 / GHSA-wrw7-89jp-8q8g) | `src-tauri/Cargo.lock`, `Cargo.toml` |
| Diálogos nativos Linux por `xdg-desktop-portal` (sin enlazar GTK3 extra) | `tauri-plugin-dialog` (`xdg-portal`) |

### pnpm 12 y el grafo de dependencias

`packageManager: pnpm@12.26.0` hace que `pnpm-lock.yaml` empiece por un documento
de entorno (`packageManagerDependencies` y los binarios `@pnpm/exe.*`). Hasta el
2026-11-03 Dependabot y el grafo de GitHub solo leían el primer documento y
reportaban cero dependencias; el fallo está corregido y verificado con lockfiles
de dos documentos. Tras subir de pnpm conviene lanzar **Security → Dependabot
alerts → Refresh** una vez para reconstruir el grafo. `pnpm install
--frozen-lockfile` falla si el pin de `packageManager` y el documento del
lockfile no coinciden, así que subir de versión exige regenerar el lockfile y
commitearlo.

## CSP del preview

Decisión (#81): el iframe de la vista previa solo puede cargar servidores locales.
`frame-src` queda en `http://localhost:* http://127.0.0.1:*`; el resto de la CSP no
cambia y el iframe conserva `sandbox="allow-scripts allow-same-origin allow-forms
allow-modals allow-downloads"`. El puerto y la ruta siguen siendo libres porque
cada proyecto de desarrollo usa el suyo (Vite por defecto en `localhost:5173`).

Alcance:

- Preview local por `http://localhost:<puerto>` o `http://127.0.0.1:<puerto>`.
- Un preview remoto (`https://…` u otro host) deja de cargar en el iframe. No se
  amplía la CSP por defecto; si el producto lo necesita, se revisa y se añade una
  allowlist explícita de orígenes, no un comodín `http:`/`https:`.

### Verificación manual

La CSP no se puede validar en CI: hace falta abrir la ventana de Tauri.

1. Arrancar un servidor local en `http://localhost:5173` (por ejemplo, el propio
   `pnpm dev` de un proyecto template).
2. Arrancar la app con `pnpm tauri dev` en una sesión gráfica.
3. Abrir el dock de preview, usar `http://localhost:5173` y comprobar que la página
   se pinta dentro del iframe, sin errores de CSP en la consola del webview.
4. Repetir con una URL remota (por ejemplo `https://example.com`) y comprobar que
   el iframe no carga por la CSP. Ese bloqueo es el comportamiento esperado.

Estado: ejecutado con **PASS** en V-WAY-01 (2026-11-30, Wayland); evidencia en
[`verificacion-manual-paridad.md`](verificacion-manual-paridad.md).

## Preview: modelo de confianza y SSRF (#83)

El sondeo del preview (`preview_probe`) corre en Rust, fuera del sandbox del
webview, así que es una vía clásica de SSRF. La política se alinea con la CSP de
#81: **el preview es local y el sondeo no puede alcanzar nada que no sea
loopback**.

Qué se valida en `src-tauri/src/preview.rs`:

- Esquema `http://` o `https://`, sin usuario ni contraseña, sin espacios ni
  caracteres de control en host o ruta.
- Host permitido: `localhost` (sin distinguir mayúsculas), cualquier dirección
  de `127.0.0.0/8`, `::1` y su forma IPv4 mapeada en IPv6 (`::ffff:127.0.0.1`).
  Cualquier otro nombre se rechaza **antes de resolver DNS**; las IPs literales
  privadas, link-local, multicast, `0.0.0.0` y `::` se rechazan con un error
  legible que dice qué son.
- Resolución defensiva: tras resolver el nombre, **todas** las direcciones deben
  ser de loopback y se conecta a esas direcciones ya resueltas, sin volver a
  resolver. Un `localhost` manipulado en `/etc/hosts` o un intento de DNS
  rebinding no llega a abrir el socket.
- Redirecciones: **no se siguen**. Si un `3xx` trae un `Location` absoluto o
  protocol-relative (`//host/...`) fuera de loopback, el sondeo falla con
  «El preview redirige a … fuera de loopback»; una ruta relativa se queda en el
  mismo origen ya validado y se devuelve el `3xx` sin seguirlo.
- Límites: timeout de conexión de 2 s, de E/S de 3 s, respuesta máxima de
  128 KiB y título recortado a 120 caracteres.

**Preview remoto:** no está soportado y no se habilita por comodín. Si algún día
el producto lo necesita, hace falta una allowlist explícita de `host:puerto` en
este módulo **y** ampliar `frame-src` en la CSP; ambas cosas se revisan juntas.

Limitaciones asumidas:

- Un webview comprometido todavía puede escanear puertos de loopback y hacer un
  `GET` a servicios locales (Vite, opencode, etc.). El sondeo no reenvía cookies
  ni cuerpo, descarta la respuesta salvo estado, cabeceras de marco y título, y
  acota tiempos y tamaño; el riesgo residual es el propio de un preview local.
- Para `https` solo se comprueba que el puerto acepta conexión: no hay handshake
  TLS ni validación de certificado (`verified: false` en el resultado).
- `open_external` mantiene la validación de URL http(s) pero no exige loopback:
  delega en el navegador del usuario, no hace la petición la app.
- La comprobación es del backend. La CSP sigue siendo la barrera del iframe; una
  URL remota se sondea con error y no se embebe.

Tests de regresión en `preview.rs`: host remoto, IP privada, link-local,
redirección absoluta a otro host, redirección protocol-relative a IP privada,
redirección relativa permitida y sondeo feliz contra un servidor HTTP en
`127.0.0.1`.

## Descarga de catálogos remotos (SSRF)

Los catálogos de MCPs/plugins descargan JSON desde URLs que llegan del webview.
La política vive en `src-tauri/src/catalog_http.rs`: solo `http(s)` sin
credenciales, sin espacios ni controles; se rechazan hosts literales
`localhost`/privados; se resuelve el nombre y **todas** las IPs deben ser
públicas; el cliente HTTP usa esas IPs ya resueltas (`resolve_to_addrs`), de modo
que un DNS rebinding no puede cambiar el destino a loopback/LAN/metadatos entre
la validación y la conexión. No se siguen redirecciones, hay timeout y tope de
bytes leído por chunks. La resolución DNS bloqueante se ejecuta en
`spawn_blocking`.

## Artefactos de feature

`write_feature_artifact` solo escribe nombres de la allowlist (`BRIEF.md`,
`DECOMPOSITION.md`, `NOTES.md` y prefijos `RECON-`/`PLAN-`/`VERIFY-`), en la
carpeta de la feature y sin `..` ni separadores. Además, el contenido se mide en
bytes UTF-8 **antes** de crear el directorio o escribir: más de 1 MiB devuelve
error y no deja fichero. Los artefactos son notas de coordinación, no adjuntos.

La lectura (`feature_artifacts`) sigue mostrando lo que ya exista en disco,
aunque se haya creado fuera de la app o supere el tope; el límite aplica a las
escrituras que pasan por el comando.

## Pendiente o limitado por el plan

- `secret_scanning_non_provider_patterns` y `secret_scanning_validity_checks`
  siguen desactivados: GitHub los marca como funciones de GHAS de pago.
- CodeQL por defecto (default setup) no soporta Rust; se usa workflow avanzado con
  `build-mode: none` para los dos lenguajes.
- La CSP está activa con `connect-src` acotado a los servidores opencode locales y
  al IPC de Tauri, y `frame-src` acotado a localhost. Falta un arranque manual con
  entorno gráfico para confirmar ambas cosas (en esta máquina no se abre la ventana
  ni con la build anterior); los pasos están en «CSP del preview».

## Depende de una persona

- No reactivar el auto-borrado de ramas head mientras `sync-develop.yml` abra
  el PR de sync con `main` como head: el 2026-11-24 GitHub borró `main` al
  mergear el PR #59 (main → develop). Se restauró en `8525d6c` (release 0.2.2).
  Los rulesets de `main` y `develop` ya no tienen bypass y bloquean el borrado.
- Rotar `RELEASE_PLEASE_TOKEN` cuando caduque y mantener sus permisos en
  `Contents`, `Pull requests` y `Workflows` (escritura).
- Guardar copia de `~/.config/opentemplates/updater.key` y su contraseña (la
  contraseña en el gestor de contraseñas, no junto a la clave): sin ellas no se
  pueden firmar actualizaciones ni reponer los secretos del entorno `release`.
- Revisar los avisos de Dependabot y de CodeQL cuando lleguen.

## Proxy del preview y selector de elemento

El modo selección usa un proxy propio (`src-tauri/src/preview_proxy.rs`, opción
D de `docs/preview-viabilidad.md`); la CSP de la app y `capabilities/` **no
cambian**. El contenido remoto sigue sin poder invocar IPC de Tauri.

- **Solo loopback**: upstream validado como en `preview_probe`
  (`parse_target` + `validate_preview_host`, sin credenciales, sin espacios;
  rechazo pre-DNS; **todas** las IPs resueltas loopback; **revalidación por
  petición** anti rebinding con `connect`; sin seguir redirecciones fuera de
  loopback; `Location` reescrito al origen proxy solo para el **mismo** origen
  upstream, otro puerto o host se rechaza; rutas saneadas sin `..`, sin
  absolute-form, sin `\\`, sin prefijo `/__ot__`; no es relay arbitrario;
  upstream **fijo**, no se acepta host/esquema por petición). Listener
  **`127.0.0.1:0`**, timeouts, topes de tamaño; hop-by-hop filtradas;
  `X-Frame-Options`/`frame-ancestors` neutralizados; `Set-Cookie` sin `Domain`
  foráneo/`Secure`, `Path=/`; `X-Content-Type-Options: nosniff`.
- **Ticket del diálogo**: `SessionFileTicket`/`begin_session_file` sin cambios
  (**no** se añade diálogo nativo nuevo ni `SessionFileMode`).
  `preview_proxy_start` solo invocable por el webview de la app: valida
  upstream y `app_origin` (lista blanca) y crea el proxy; **no** hay ticket
  interno de proxy porque se emitía y consumía en la misma llamada sin
  consumidor externo, así que no aportaba garantía real. La protección efectiva
  es el **token de sesión aleatorio obligatorio** en el listener, llevado en
  la **ruta**
  (`/__ot__/t/<token>/…`, comparación de prefijo; Host check
  `127.0.0.1:<puerto>` anti DNS-rebinding; nuestro token no se reenvía
  upstream). Se usa la ruta y no una cookie porque el iframe es cross-site
  (`tauri://localhost` → `http://127.0.0.1`) y WebKit no guarda/envía cookies
  de terceros; se acepta también `?__ot_token=`/cookie por compatibilidad.
  El HTML y el CSS proxied reescriben URLs absolutas al prefijo con token y se
  responde `Referrer-Policy: no-referrer` para no filtrarlo a terceros;
  recurso `/__ot__/selector.js` bajo el mismo prefijo; `preview_proxy_stop` +
  limpieza al salir/desmontar; `AppState` limpia). Diferencia deliberada con
  `SessionFileTicket` (un solo uso): un proxy transparente hace muchas
  peticiones; ligadura + TTL + parada sustituyen el consumo único. El contenido
  del iframe no puede pedir tickets.
- **CSP acotada**: app intacta (`default-src 'self'; script-src 'self';
  frame-src http://localhost:* http://127.0.0.1:*; connect-src … loopback …`);
  proxy origin loopback casa `frame-src`; sin `unsafe-inline` nuevo en la app;
  iframe `sandbox` sin cambios; sin `*`; sin ampliar `connect-src`. En
  respuestas **proxied** se ajusta mínimamente la CSP upstream (quita
  `frame-ancestors`, añade `'self'` a `script-src`, sin `'none'`) y se quitan
  `X-Frame-Options`; **no se debilita la CSP de la app**. Script inyectado
  servido desde origen proxy, `<script>` no inline en la app.
- **Nada de abrir red arbitraria**: ver "solo loopback"; `capabilities`
  intactas; sin `open_external` nuevo; sin CORS nuevo; sin passthrough de
  `Origin`/`Referer` upstream; `postMessage` con origen proxy exacto +
  `event.source === iframe.contentWindow` + `nonce` + `source` + `version` +
  esquema + recorte; `targetOrigin` exacto (nunca `'*'`); payload tratado como
  **dato no confiable**, no instrucciones; comandos al iframe solo al origen
  padre verificado. CSP no verificable en CI; pasos manuales como el resto de
  §"CSP del preview".

Limitaciones: el token vive en la URL del iframe (mitigado con
`Referrer-Policy: no-referrer`, sin reenviarlo upstream, y se limpia de la ruta
que recibe el agente); fidelidad vía proxy (CSP upstream estricta, URLs
absolutas a origen upstream, cookies `SameSite`/`Domain`, service workers,
HMR/WS y módulos ESM dinámicos no reescritos en fase 1) degrada solo en modo
selección; procesos locales residual (como §SSRF #83); `https` loopback
upstream sin verificar TLS. Screenshot y consola pospuestos a fase 2.

Tests: `preview_proxy.rs` (token, host anti-rebinding, ruta saneada, no
arbitrario, no-redirección, inyección, `Location`, `Set-Cookie`, CSP, servidor
real, script) + `preview.rs` sin regresión + TS `element.test.ts` +
`PreviewDock.test.tsx`. El plan de la sesión no se versiona.
