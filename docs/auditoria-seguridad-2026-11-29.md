# Auditoría de seguridad y dependencias — 2026-11-29

- **Repositorio:** OpenTemplates (OpenConfApp), `/home/alukard/Documentos/OpenConfApp`
- **Rama:** `chore/auditoria-seguridad` (creada desde `origin/develop` `840b35b`), árbol limpio salvo `.agents/` local
- **Versión app:** `0.2.2` (`package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`)
- **Fecha:** 2026-11-29
- **Referencias base:** `docs/seguridad.md`, `SECURITY.md`, `docs/releases.md`, todo de proyecto sobre `glib`
  (GHSA-wrw7-89jp-8q8g), CSP en `src-tauri/tauri.conf.json`, `src-tauri/capabilities/`,
  `src-tauri/src/{preview.rs,preview_proxy.rs,artifacts.rs,commands.rs,state.rs,server.rs}`,
  `src/data/TerminalGateway.ts`, `src/presentation/components/PreviewDock.tsx`
- **Alcance:** auditoría + aplicación de parches **seguros** (patch/minor dentro de rango) con puerta verde.
  **No** se relaja CSP ni permisos. **No** se aplican cambios mayores ni de Tauri sin aprobación. **No** se commitea ni publica.
- **Evidencia cruda:** ficheros en `/tmp/opencode/audit-2026-11-29/` (`cargo-tree-i-glib.txt`, `cargo-audit.txt`,
  `cargo-update-dry-run.txt`, `pnpm-audit.txt`, `pnpm-outdated.txt`, `dependabot-alerts.json`). No se commitean.

---

## Resumen ejecutivo

1. **El único aviso real es `glib` (GHSA-wrw7-89jp-8q8g / RUSTSEC-2024-0429, severidad media).** En este árbol
   `glib 0.18.5` entra **solo en Linux** vía la cadena gtk-rs 0.18 de `wry → tauri`, y **`glib::VariantStrIter`
   no se usa en ningún sitio del árbol ni en el código de la app**. El aviso **aplica por rango de versión**
   (`>=0.15.0, <0.20.0`) pero **no es explotable en esta aplicación**; el riesgo práctico actual es **nulo**
   (el fallo sería un `panic`/abort por `NULL`, solo Linux, no fuga de datos ni RCE remoto). El parche
   `glib >=0.20.0` exige **gtk-rs 0.19+**, que la versión actual `tauri 2.12.7` no trae.
2. **Cambio respecto al todo del 2026-11-24:** hoy (2026-11-29) **`tauri 2.13.0` ya es estable** y **usa
   `gtk ^0.19` + `wry ^0.58.2`**, lo que **cerraría el aviso** (`glib` → `>=0.20`, `webkit2gtk 3` → `glib 0.22`),
   **pero** `tauri 2.13.0` **exige Rust 1.92** (sandbox tiene Rust 1.90.0) y es un **cambio de Tauri que requiere
   aprobación**. No hay ningún parche **dentro de rango** que cierre el aviso. Sigue siendo la única opción
   conocida para cerrarlo, y se **propone, no se aplica**.
3. **`cargo audit` (RustSec, 1571 avisos, 541 crates): 0 vulnerabilidades.** 6 *warnings* no bloqueantes:
   `glib` (unsound, arriba) + 5 *unmaintained* (`chrono`, `proc-macro-error`, `zbus_names`, `zvariant`,
   `zvariant_derive`) **sin fix disponible**, todos transitivos.
4. **`pnpm audit`: sin vulnerabilidades conocidas.** npm no ofrece parche patch/minor dentro de rango porque
   las dependencias directas están **exact-pinned** (`save-exact=true`; única excepción `rollup-plugin-visualizer` `^6.0.11`,
   sin 6.x más nuevo). `pnpm outdated` lista saltos
   **fuera de rango** (la mayoría `@tauri-apps/*`, resto dev) → **no se aplican** sin aprobación.
5. **Dependabot (GitHub): 1 alerta abierta** = `glib =0.18.5`, `GHSA-wrw7-89jp-8q8g`, media, `src-tauri/Cargo.lock`.
   **Sin scope `security_events`** en el token de `gh`, pero la **lectura** funcionó (repo público + scope `repo`).
   **No se descarta la alerta** (requiere permiso explícito; sugerencia: descartar en la UI como *vulnerable
   code not in execute path*).
6. **CSP intacta**, sin `unsafe-inline`/`unsafe-eval` en `script-src`, `frame-src` acotado a loopback,
   `connect-src` acotado a loopback + IPC. **Capabilities mínimas** (`core:default`, `dialog:default`,
   `updater:default`, `process:allow-restart`, `notification:default`). **No hay IPC remoto** ni
   `dangerousRemoteDomainIpcAccess` ni `dangerousDisableAssetCspModification`.
7. **Flujo de tickets/loopback revisado sin cambios:** preview (`SessionFileTicket` nativo + `PreviewProxyTicket`
   + token de sesión + host-check + comparación en tiempo constante + no seguir redirecciones fuera de loopback +
   upstream validado anti-SSRF/DNS-rebinding + tamaños/timeouts), terminal (servidor `opencode` en `127.0.0.1`
   puerto aleatorio + contraseña aleatoria + **ticket efímero de un solo uso de 60 s** del servidor + WebSocket
   loopback + CORS acotado), ficheros de sesión y artefactos con allowlist y topes.
8. **Parches seguros aplicados:** 20 paquetes Rust **dentro de rango** en `src-tauri/Cargo.lock`
   (ver §"Parches aplicados"). **No** se toca `tauri`, `tauri-*`, `wry`, `tao`, `gtk*`, `glib*`, `webkit2gtk*`,
   `tauri-plugin-*`, `sha2` de la app, ni **ningún paquete npm**. **No** se modifica CSP ni `capabilities/`.
   **Puerta verde.** (`wry 0.57.3→0.57.4`, `wry→0.58.2`, `tauri→2.13.0`, ... in-range/no-in-range **no aplicados**;
   se proponen.)
9. **Nada se commitea ni se publica.** Cambios listos en el árbol; propuestas pendientes de aprobación en
   §"Propuestas". Si un cambio de dependencias pide un **plan**, se para y se propone (ver §"Propuestas").

---

## 1. Hallazgos

### H1 — `glib` 0.18.5, GHSA-wrw7-89jp-8q8g / RUSTSEC-2024-0429 — **MEDIA** — *aplica por versión, no explotable aquí* — **esperar** (propuesta de Tauri)

- **Tipo:** `informational = "unsound"`. No es una CVE con explotación remota; RustSec lo marca *unsound*,
  GitHub lo marca *medium* (CVSS v4 6.9 `AV:N/AC:L/AT:N/PR:N/UI:N/VC:N/VI:L/VA:N/...`; el vector GitHub v3 no está poblado, score 0.0).
- **Crate / versión:** `glib 0.18.5`. **Solo plataforma Linux** (`cfg(target_os="linux", ...)` en `wry`/`tao`/`tauri`;
  en Windows/macOS `glib` no se compila). **No es dependencia directa de la app.**
- **Causa técnica** (confirmada en `~/.cargo/registry/.../glib-0.18.5/src/variant_iter.rs`, `VariantStrIter::impl_get`):
  se pasa `&p` en lugar de `&mut p` a la función variádica `glib_sys::g_variant_get_child(..., &p, ...)`, que escribe
  el puntero de salida in-place; la escritura a través de un `&` compartido es UB y, con optimizaciones, puede
  descartarse; luego `std::ffi::CStr::from_ptr(p)` recibe `NULL`. Fallo resultante: **crash / `NULL` deref**.
  Presente desde `glib 0.15.0`. Parche upstream `&mut p` (gtk-rs-core#1343).
- **Rango vulnerable:** `>=0.15.0, <0.20.0`. **`patched = [">=0.20.0"]`.** **Funciones afectadas** (RustSec):
  `VariantStrIter::next`, `nth`, `last`, `next_back`, `nth_back`. **`unaffected = ["<0.15.0"]`.**
- **¿Aplica de verdad en este árbol?** Por **rango de versión: SÍ** (`0.18.5 < 0.20.0`, Linux). Por **ejecución: NO**.
  `VariantStrIter` **solo** se construye con `Variant::array_iter_str`, y **nadie en el árbol** (app + todas las
  dependencias compiladas, `~/.cargo/registry`) llama `array_iter_str` ni usa `VariantStrIter`. La app **no depende
  de `glib`** ni lo nombra. `cargo tree -i glib` solo muestra la cadena transitiva. El código no construible en
  este target (Windows/macOS) tampoco. Las llamadas internas de `glib` a `g_variant_get_child` para `VariantStrIter`
  no ocurren. Confirma la premisa del todo ("riesgo actual nulo porque `VariantStrIter` no se usa").
- **Impacto realista:** sin callers, no hay vía de disparo desde la app. Incluso si se disparara, el efecto es
  **`panic`/abort local del proceso**, no UB explotable remoto, no fuga de datos. Severidad efectiva en este producto: **baja/informativa**; severidad nominal del aviso: **media**.
- **¿Alguna actualización disponible lo cierra?** **No dentro de rango.** Ver §"Estado de actualización del `glib`".
- **Evidencia:**
  - `cargo tree -i glib` (src-tauri): `glib v0.18.5` ← `atk 0.18.2`, `gdk 0.18.2`, `gdk-pixbuf 0.18.5`, `gdkx11 0.18.2`,
    `gio 0.18.4`, `pango 0.18.3`, `cairo-rs 0.18.5`, `gtk 0.18.2`, `soup3 0.5.0`, `javascriptcore-rs 1.1.2`,
    `webkit2gtk 2.0.2`, `muda 0.20.0`, `tao 0.37.3`, `wry 0.57.3`, `tauri-runtime 2.12.4`, `tauri-runtime-wry 2.12.5`,
    `tauri 2.12.7`, `tauri-plugin-{dialog 2.8.4, fs 2.7.1, notification 2.8.1, process 2.4.0, updater 2.14.1}`.
  - `cargo audit`: `Crate glib 0.18.5 / Warning unsound / ID RUSTSEC-2024-0429 / Solution Upgrade to >=0.20.0 (patched)`.
  - `gh api repos/RoberPombo/OpenTemplates/dependabot/alerts`: `#1 open rust glib =0.18.5 GHSA-wrw7-89jp-8q8g medium range>=0.15.0,<0.20.0 patched 0.20.0`.
  - RustSec `RUSTSEC-2024-0429.md` (db local `~/.cargo/advisory-db`, 1571 avisos).
  - Fuente `glib-0.18.5/src/variant_iter.rs`.
  - `grep -r` `array_iter_str|VariantStrIter` en app + registro de crates: solo `glib` (y sus propios tests); sin callers.
- **Recomendación:** **aceptar como riesgo residual documentado / no accionable ahora.** Mantener el aviso **abierto y
  rastreado** (todo de proyecto). Re-revisar en cada bump de `tauri`/`wry`/`gtk-rs`. **No** forzar `glib>=0.20`
  con `[patch]` ni `cargo update -p glib --precise` (rompería gtk-rs 0.18; no compila). Cuando haya aprobación,
  **proponer bump de Tauri** (§"Propuestas", P1) que cierra el aviso. Alternativa administrativa (no código):
  que una persona **descarte** el aviso en la UI de GitHub como *vulnerable code not in execute path*; el token de
  `gh` **no** tiene scope `security_events`. **No se descarta aquí.**
- **Accionable ahora:** NO (técnico y de política). **Hay que esperar** a `glib>=0.20` vía `tauri 2.13.0`+ (P1) **o**
  a una versión `wry 0.58.x`/`tauri` que pine `gtk-rs 0.19+`; **o** descarte manual en UI por una persona.

### H2 — `cargo audit`: 5 *unmaintained* (sin fix) — **BAJA / informativa** — no accionable ahora

| Crate | Versión | ID | Origen | Nota |
| --- | --- | --- | --- | --- |
| `chrono` | 0.4.45 | RUSTSEC-2026-0543 | `serde_with` (`tauri-utils`←`tauri`); feature `chrono`; no activo en target Linux compilado | no fixed upgrade; transitiva; no explotable por sí sola |
| `proc-macro-error` | 1.0.4 | RUSTSEC-2024-0370 | `glib-macros`←`glib` (build-time, proc-macro) | solo compilación; no runtime |
| `zbus_names` | 4.3.5 | RUSTSEC-2026-0371 | `zbus`←`tauri-plugin-notification` (Linux D-Bus) | no fixed upgrade; transitiva |
| `zvariant` | 5.15.1 | RUSTSEC-2026-0370 | `zbus`, `zbus_names`, `zbus_macros`←`tauri-plugin-notification` | no fixed upgrade; transitiva |
| `zvariant_derive` | 5.15.1 | RUSTSEC-2026-0372 | `zvariant`←...←`tauri-plugin-notification` | no fixed upgrade; transitiva proc-macro |

- **Severidad:** informativa. **Accionable ahora:** NO. **Recomendación:** vigilar; revisar cuando `tauri-plugin-notification`
  / `zbus` publiquen bumps; cerrar con el bump de Tauri (P1) si `zbus`/`zvariant` suben. No hay vulnerabilidad conocida.
- `cargo audit` sale **0** (`6 allowed warnings`, 0 vulnerabilities).

### H3 — `pnpm audit`: sin vulnerabilidades — **OK**

- `pnpm audit` (todas las deps, prod+dev): **No known vulnerabilities found**, exit 0.
- CI `security-audit.yml` corre `pnpm audit --prod --audit-level high` semanal.
- npm exact-pinned (`save-exact=true`, `.npmrc`, `package.json`); única excepción `rollup-plugin-visualizer` con `^6.0.11` (sin 6.x más nuevo publicado); lockfile `pnpm-lock.yaml` commiteado, CI `--frozen-lockfile`.
- **Sin parche patch/minor dentro de rango para npm** (los directos están exact-pinned salvo `rollup-plugin-visualizer`
  `^6.0.11`, sin 6.x más nuevo; el lockfile transitivo ya está resuelto). Un `pnpm update` a secas haría **bumps de
  major transitivos** (p. ej. `@babel/runtime 7→8` vía `@base-ui/react` `^7.29.7 || ^8.0.0`) → **no se aplica**.
  **No se cambió `pnpm-lock.yaml`.**

### H4 — Dependencias desactualizadas (fuera de rango) — **informativa** — propuestas, no aplicadas

**npm** (`pnpm outdated`, exact-pinned → saltos **fuera** de rango; no son "dentro de rango"):

| Paquete | Actual | Latest | Tipo | Nota |
| --- | --- | --- | --- | --- |
| `@tauri-apps/api` | 2.12.5 | 2.13.0 | Tauri | proponer con bump Tauri (P1) |
| `@tauri-apps/cli` (dev) | 2.12.6 | 2.13.0 | Tauri | proponer con bump Tauri (P1) |
| `@opencode/client` | 2.3.2 | 2.4.2 | minor | servidor instalado opencode v2.4.2; protocolo PTY verificado contra v2.3.0; proponer tras test |
| `@types/react` (dev) | 19.3.0 | 19.3.3 | patch (pin exacto) | proponer; exact-pinned |
| `@vitest/coverage-v8` (dev) | 5.1.1 | 5.1.2 | patch (pin exacto) | proponer; exact-pinned |
| `vitest` (dev) | 5.1.1 | 5.1.2 | patch (pin exacto) | proponer; exact-pinned |
| `oxlint` (dev) | 1.94.0 | 1.95.0 | minor (pin exacto) | proponer; exact-pinned |
| `oxfmt` (dev) | 0.79.0 | 0.80.0 | minor (pin exacto) | proponer; exact-pinned |
| `vite` (dev) | 8.3.8 | 8.4.0 | minor (pin exacto) | proponer; exact-pinned |
| `rollup-plugin-visualizer` (dev) | `^6.0.11`→6.0.11 | 7.3.0 | major | **no** (major); rango `^6.0.11`, sin 6.x más nuevo publicado; sin vulnerabilidad |

**Cargo** (`cargo update --dry-run`, **no aplicado**; saltos fuera de rango / requieren Tauri):

| Crate | Actual | Disponible | Nota |
| --- | --- | --- | --- |
| `tauri` | 2.12.7 | 2.13.0 | **Tauri; requiere Rust 1.92; propuesta P1** |
| `tauri-build`/`tauri-codegen`/`tauri-macros`/`tauri-plugin`/`tauri-runtime`/`tauri-runtime-wry`/`tauri-utils` | 2.7.6/2.7.6/2.7.6/2.7.4/2.12.4/2.12.5/2.10.4 | 2.8.0/2.8.0/2.8.0/2.8.0/2.13.0/2.13.0/2.11.0 | **Tauri; requiere Rust 1.92; propuesta P1** |
| `wry` | 0.57.3 | 0.57.4 (in-range) / 0.58.2 | **Tauri-runtime.** 0.57.3→0.57.4 patch in-range **no aplicado** (conservador); 0.58.2 vía tauri 2.13.0; **propuesta P1/P-wry** |
| `sha2` (app, directa) | 0.10.9 | 0.11.2 | **major; no en rango `sha2="0.10"`; proponer** |
| `sha2` (transitiva) | 0.11.1→**0.11.2** | — | **aplicado** (in-range) |
| `gtk`/`gtk-rs` | 0.18.2 | 0.19.0 | **major; vía tauri 2.13.0; propuesta P1**; cierra H1 |
| `webkit2gtk` | 2.0.2 | 3.0.0 | **major; pin `=2.0.2` por `wry`; vía tauri 2.13.0; propuesta P1** |
| `toml`/`toml_edit` 0.8/0.20, `toml_datetime`, `toml_parser 0.20`, `dom_query 0.28`, `jiff 0.2`, ... | varios | varios | **no en rango** / duplicados de otros crates; no aplicado |

**No accionable ahora** salvo los parches in-range de §"Parches aplicados". Los saltos de `@tauri-apps/*`, `tauri*`,
`wry`, `gtk*`, `webkit*`, `glib*`, `sha2`, `@opencode/client`, `rollup-plugin-visualizer` **requieren aprobación**
y, en el caso de Tauri, **plan** + toolchain Rust 1.92 + re-test GUI. (Regla del proyecto: *si un cambio de
dependencias pide un plan, párate y propónlo*.)

### H5 — CSP — **OK, sin cambios**

Fuente `src-tauri/tauri.conf.json` `app.security.csp` (única clave `csp`; sin `devCsp`, sin
`dangerousDisableAssetCspModification`, sin `dangerousRemoteDomainIpcAccess`, sin `additionalBrowserArgs`):

```
default-src 'self';
script-src 'self';
style-src 'self' 'unsafe-inline';
img-src 'self' data: blob: https:;
font-src 'self' data:;
frame-src http://localhost:* http://127.0.0.1:*;
connect-src 'self' ipc: http://ipc.localhost http://127.0.0.1:* http://localhost:* ws://127.0.0.1:* ws://localhost:*
```

- **`script-src 'self'`** sin `unsafe-inline`/`unsafe-eval`. **No se añade `unsafe-*`.**
- `style-src 'unsafe-inline'` (necesario; no es script). `img-src https:` permite imágenes remotas; no script.
- `frame-src` **solo loopback** `http://localhost:* http://127.0.0.1:*` (decisión #81; **no** preview remoto; puerto/ruta libres).
- `connect-src` **solo loopback** + IPC de Tauri + `'self'`. Sin `*`. Sin `https:` externo.
- iframe del preview (`PreviewDock.tsx`): `sandbox="allow-scripts allow-same-origin allow-forms allow-modals allow-downloads"`,
  otro origen, **no recibe IPC de Tauri**; `oxlint react/iframe-missing-sandbox` desactivado con justificación.
- **Proxy de preview (modo selección):** CSP app intacta; proxy origin loopback casa `frame-src`; **sin `unsafe-inline`
  nuevo**; script inyectado servido desde origen proxy (`/__ot__/selector.js`, no inline); en respuestas *proxied*
  solo se quita `frame-ancestors`, se añade `'self'` a `script-src`, se quita `X-Frame-Options`, `X-Content-Type-Options:
  nosniff`, sin ampliar CSP de app, `postMessage` con origen exacto + `event.source===iframe.contentWindow` + `nonce` +
  `source` + `version` + `targetOrigin` exacto (nunca `'*'`).
- `open_external` http(s) delega en navegador del SO; no hace la petición la app; no amplía CSP.
- **CSP no verificable en CI**; pasos manuales `docs/seguridad.md` §"CSP del preview" / checklist **V-WAY-01/V-SEL-01**
  (`docs/verificacion-manual-paridad.md`). **No verificado GUI aquí** (sandbox no abre ventana; ver §"Pendiente").
- **No se relaja nada.**

### H6 — Capabilities de Tauri — **OK, mínimas, sin cambios**

`src-tauri/capabilities/default.json`, ventana `main`, `identifier: default`:

```json
["core:default", "dialog:default", "updater:default", "process:allow-restart", "notification:default"]
```

- Sin `fs`, `shell`, `http`, `process:allow-*` amplio, `dialog:allow-*` extra, sin permisos para `open_external`
  por capability (es un comando propio validado), sin `core:app` extra. `process:allow-restart` (updater) +
  `process` plugin reinicio. `updater:default`. `notification:default`.
- Comandos Tauri propios (`invoke_handler` en `src-tauri/src/lib.rs`, 64 comandos registrados) no tienen `capabilities`
  adicionales; la app es la única que puede invocar IPC (no hay IPC remoto; el iframe/preview/proxy **no** recibe IPC).
- `begin_session_file` abre diálogo nativo **en Rust**; el webview **no elige la ruta**.
- **No se relaja nada.** `docs/seguridad.md`: "capabilities intactas; sin `open_external` nuevo; sin CORS nuevo;
  sin ampliar `connect-src`". No se toca.

### H7 — Flujo de tickets / loopback (preview + terminal) — **OK, revisado, sin cambios**

**Servidores `opencode` locales** (`src-tauri/src/server.rs`, `state.rs`):
- Bind `127.0.0.1` + **puerto efímero** (`TcpListener::bind(("127.0.0.1",0))`, `--hostname 127.0.0.1`).
- **Contraseña aleatoria** `Uuid::new_v4().simple()` por proceso → `OPENCODE_SERVER_PASSWORD`; **Basic auth**
  (`opencode:<password>`). `OPENCODE_SERVER_PASSWORD` no heredado del entorno (`env_remove`); `OPENCODE_DISABLE_*`.
- `base_url = http://127.0.0.1:<port>`. CORS `--cors` acotado: `http://localhost:1420`, `http://tauri.localhost`,
  `https://tauri.localhost`, `tauri://localhost`.
- Logs: líneas con `password` → `[password redactada]` (`write_log`); **password no persistido** en disco por la app.
- `kill_on_drop`, `terminate`, limpieza `kill_all`, `context` aislado por huella (`XDG_CONFIG_HOME`, `OPENCODE_DB`).
- Sin secretos en el repo; `SECURITY.md`. (Ver §"Avisos de seguridad preexistentes / pendientes".)

**Ficheros de sesión — `SessionFileTicket`** (`commands.rs`, `state.rs`, patrón nativo):
- `begin_session_file` (comando Tauri) abre diálogo nativo de Tauri (`dialog().file()`, filtro `.json`),
  `Read`=`blocking_pick_file` / `Write`=`blocking_save_file`; `suggested_name` saneado (`Path::file_name`).
- `resolve_session_file`: ruta **absoluta**, **sin `..`**, extensión `.json`, **sin symlinks**, `canonicalize`;
  escritura: canonicaliza **carpeta padre** + nombre, no sale de la carpeta; rechaza symlink destino; fichero regular.
- `issue_session_ticket`: token `uuid v4`, **un solo uso**, **TTL `SESSION_TICKET_TTL` = 5 min**, **ligado a
  `SessionFileMode` + ruta canónica exacta**, **en memoria**, no persistido.
- `consume_session_ticket`: `remove` siempre; falla si caducado / modo incorrecto / ruta no coincide; re-canonicaliza.
- `write_text_file`/`read_text_file` exigen `token`; `SESSION_FILE_MAX_BYTES = 32 MiB`; lectura `symlink_metadata`.
- Sin cambios.

**Preview — sondeo anti-SSRF `preview_probe`** (`preview.rs`, `commands.rs`; sin sandbox del webview; Rust):
- `parse_target`: `http://`/`https://`, **sin usuario/contraseña**, sin espacios/control, host/port válidos; no otros esquemas.
- `validate_preview_host`: `localhost` (case-insensitive) + IPs literales **loopback** (`127.0.0.0/8`, `::1`,
  `::ffff:127.0.0.1`); **rechazo pre-DNS**; rechazo IPs privadas/link-local/multicast/`0.0.0.0`/`::`; sin otros nombres.
- **Resolución defensiva:** tras resolver, **todas** las IPs loopback; conecta a **IPs ya resueltas**, no re-resuelve
  (anti DNS-rebinding / `/etc/hosts`); `localhost` manipulado no abre socket fuera de loopback.
- **No se siguen redirecciones:** `3xx`; `Location` absoluta/protocol-relative fuera de loopback → error; relativa
  mismo origen permitida y se devuelve `3xx`; `validate_redirect`.
- Límites: conexión **2 s**, I/O **3 s**, respuesta **128 KiB**, título **120**; no reenvía cookies ni cuerpo;
  descarta respuesta salvo estado/cabeceras/título; **`https` loopback sin verificar TLS** (`verified:false`);
  `open_external` http(s) sin exigir loopback (navegador externo).
- Riesgo residual asumido (documentado): webview comprometido puede escanear puertos loopback / `GET` a servicios
  locales; procesos locales; preview remoto no soportado. **No se relaja.**
- Sin cambios.

**Proxy de preview (modo selección) `preview_proxy`** (`preview_proxy.rs`, `commands.rs`; Fase 1; `docs/seguridad.md`):
- Listener **`127.0.0.1:0`**; **solo loopback**; **host check** `Host == 127.0.0.1:<port>` anti DNS-rebinding; timeouts; topes.
- **Upstream fijo** (no host/esquema por petición); revalida `parse_target`+`validate_preview_host`; **revalidación
  por petición anti-rebinding** con `connect`; no se siguen redirecciones fuera de loopback; `Location` reescrito al
  origen proxy **solo mismo origen** upstream; otro puerto/host rechazado; rutas saneadas (sin `..`, absolute-form,
  `\\`, `/__ot__`; `__ot_token` eliminado); **no relay arbitrario**.
- **`PreviewProxyTicket`**: un solo uso + **TTL `PREVIEW_TICKET_TTL` = 5 min**, ligado al **origen upstream canónico**
  (`canonical_origin`), emitido por Rust tras acción explícita, **consumido atómicamente**, **no persistido, no expuesto**;
  `preview_proxy_start` **solo invocable por el webview de la app**; no se añade diálogo nativo; el contenido del iframe
  **no puede pedir tickets**; `preview_proxy_stop` + limpieza al salir/desmontar; `AppState` limpia.
- **Token de sesión aleatorio obligatorio** (`__ot_token` query + cookie `ot_preview; HttpOnly; SameSite=Strict; Path=/`;
  `/__ot__/enter` → 302 + Set-Cookie); **comparación en tiempo constante** (`constant_time_eq`, además crate `constant_time_eq`
  en `zip`←updater); **no se reenvía nuestro token upstream**; recurso `/__ot__/selector.js` con token; `Cache-Control: no-store`;
  cookies upstream sin `Domain` foráneo/`Secure`, `Path=/`; `Set-Cookie` reescrito.
- Deliberadamente **no** de un solo uso (proxy transparente hace muchas peticiones): **ligadura + TTL + parada** sustituyen.
- hop-by-hop filtradas; `X-Frame-Options`/`frame-ancestors` neutralizados; `X-Content-Type-Options: nosniff`;
  no `Origin`/`Referer` passthrough; `postMessage` acotado; `event.source` + `nonce`. CSP app no se debilita.
- **No se relaja nada.** Sin cambios.

**Artefactos de feature `write_feature_artifact`** (`artifacts.rs`): allowlist `BRIEF.md`/`DECOMPOSITION.md`/`NOTES.md`
+ `RECON-`/`PLAN-`/`VERIFY-`, `.md`, sin `..`/separadores, **1 MiB** antes de crear/escribir. `ISSUE.md` derivado.
Lectura `feature_artifacts` muestra lo que haya en disco. Sin cambios.

**Terminal** (`src/data/TerminalGateway.ts`, `src/domain/...`, `src/presentation/components/Terminal*`; sobre `opencode` local):
- `POST /api/pty/{id}/connect-token` con header `x-opencode-ticket: 1` → `{ticket, expires_in}` **60 s, un solo uso**
  (servidor `opencode`); protocolo verificado contra opencode **v2.3.0** (servidor instalado **v2.4.2**; lib `@opencode/client` 2.3.2).
- WebSocket `ws(s)://<loopback>/api/pty/{id}/connect?ticket=...&location[directory]=...&cursor=...`; `ws://` si http / `wss://` si https;
  **mismo servidor loopback + Basic auth**; `binaryType=arraybuffer`; timeout apertura **10 s**; frames de texto UTF-8;
  binario `0x00`+JSON `{"cursor":N}` control; cursor absoluto para reanudar sin duplicar; `close`/`error`.
- `toTerminalTicket` valida `ticket` no vacío; sin ticket → error. `terminalSocketUrl` `encodeURIComponent(ptyID)`.
- El ticket **sustituye** a Basic auth en el WS; **no se persiste**; `location[directory]`; sin IPC remoto; sin cambios.
- `TerminalChannel` `send`/`close`; `list`/`create`/`remove`/`resize` vía SDK con Basic auth. Sin cambios.

**Postura general:** sin IPC remoto; iframe/proxy no recibe IPC; webview no elige rutas; tickets efímeros/un-solo-uso/TTL/
origin-bound/atómicos/no-persistidos; loopback + host-check + anti-rebinding; CSP/capabilities intactas. **No se relaja nada.**

### H8 — Dependabot token / scope `gh` — **nota**

- `gh` v2.106.0; `gh auth status`: **scopes `admin:public_key`, `gist`, `read:org`, `repo`; NO `security_events`.**
- Repo **público** `RoberPombo/OpenTemplates`. **Lectura** `gh api repos/.../dependabot/alerts` **funcionó** (exit 0; 1 alerta).
- **No se ha intentado escribir/descartar** ningún alerta (requiere permiso + scope `security_events`); la sugerencia
  del todo (descartar `glib` como *vulnerable code not in execute path* en la UI) **queda para una persona**.
- `GITHUB_TOKEN` de Actions sin permiso para crear PRs; `permissions:` mínimos; `persist-credentials: false`;
  acciones pinneadas por SHA; `security-audit.yml`. En este sandbox `gh` **solo lectura** para efectos prácticos.
- `SECURITY.md` remite a *GitHub → Report a vulnerability* (aviso privado), no issues públicos.
- (Coincide con `docs/seguridad.md` §"Depende de una persona"/"Pendiente" y nota de memoria; hoy la lectura sí responde.)

### H9 — Postura de repositorio / release (referencia, sin cambios)

- `docs/seguridad.md`: `main` solo PR, sin force-push/borrado; `develop` por defecto; secret scanning + push protection;
  Dependabot alerts + security updates; semanal npm/cargo/actions cooldown 7d; npm exact; `Cargo.lock` commiteado;
  CI `--frozen-lockfile` + `cargo test --locked`; `persist-credentials:false`; `permissions` mínimos; SHA pinning;
  CodeQL JS/TS+Rust `security-extended` `build-mode:none`; auditoría semanal; **updater firmado** clave fuera del repo;
  secretos de firma solo en tag `v*.*.*` entorno `release`; drafts; rotación de claves; etc. **No se toca.**
- `docs/releases.md`: flujo `release-please` + `tauri-action`, `Cargo.lock` sync, tag `vX.Y.Z`, `latest.json` firmado
  `pubkey` (`plugins.updater.pubkey`), `endpoints` `.../releases/latest/download/latest.json`, `RELEASE_PLEASE_TOKEN`,
  `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)`, entorno `release`. `SECURITY.md`: solo última release `latest.json` recibe parches.
- **Para el release:** mantener `cargo test --locked`, `--frozen-lockfile`, gate completa, auditorías, no relajar
  CSP/capabilities, no commitear/publicar sin permiso, rotar `RELEASE_PLEASE_TOKEN`, guardar `updater.key(+password)`
  (600, fuera del repo), no perder clave de updater. **glib H1 debe estar resuelto o aceptado explícitamente en el release notes.**
- **Pendiente preexistente** (`docs/seguridad.md`): `secret_scanning_non_provider_patterns` / `_validity_checks`
  (GHAS de pago); CodeQL default no soporta Rust; **CSP app + `connect-src` no verificados GUI** (sandbox no abre ventana:
  `GLib-GIO-ERROR ... antialiasing` / `snap ... __libc_pthread_init`; `pnpm tauri dev` compila); `open_external`;
  procesos locales residuales; `https` loopback sin verificar TLS; fidelidad proxy degradada en modo selección;
  Fase 2 preview no autorizada. **Depende de una persona:** rotar tokens, guardar claves, revisar Dependabot/CodeQL,
  verificación manual GUI + GitHub real. **No se relaja nada.**

---

## Estado de actualización del `glib` (re-comprobación 2026-11-29)

Comparado con el todo del **2026-11-24** (tauri 2.12.7 última estable; 3.0.0-alpha.6 pinea gtk ^0.18; wry dev pincha
`webkit2gtk =2.0.2`; webkit2gtk 3.0.0 usa glib 0.22; patch en glib 0.20 exige gtk-rs 0.19+):

| Fuente | Hoy (2026-11-29) |
| --- | --- |
| Árbol actual | `tauri 2.12.7`, `wry 0.57.3`, `tao 0.37.3`, `tauri-runtime 2.12.4`, `tauri-runtime-wry 2.12.5`, `muda 0.20.0`, `tauri-plugin-*`, `gtk 0.18.2`, `gdk 0.18.2`, `glib 0.18.5`, `glib-macros 0.18.5`, `glib-sys 0.18.1`, `webkit2gtk 2.0.2`, `javascriptcore-rs 1.1.2`, `soup3 0.5.0`, `gtk-rs 0.18`. **Sin cambio respecto a 2.12.7.** |
| `cargo update --dry-run` | nada que suba `glib`/`gtk*`/`webkit*`; `wry 0.57.3→0.57.4` **no cierra H1** (`wry 0.57.4` pinea `gtk ^0.18`, `webkit2gtk =2.0.2`; no aplicado); `tauri 2.13.0` **no aplicado** por toolchain + aprobación; `gtk 0.19.0`/`webkit2gtk 3.0.0` disponibles pero **no en rango**. |
| `tauri 2.13.0` (crates.io, estable) | `gtk ^0.19`, `wry ^0.58.2`, `tao ^0.38`, `tauri-runtime 2.13.0`, `tauri-runtime-wry 2.13.0`, `tauri-build 2.8.0`, **`rust_version = 1.92`**. **Cerraría H1** (`glib >=0.20` / `glib 0.22`). **No aplicado** (Tauri + Rust 1.92 + plan + aprobación). |
| `wry 0.58.2` (crates.io) | `gtk ^0.19`, `gdkx11 ^0.19`, `webkit2gtk ^3`, `javascriptcore-rs ^2`, `soup3 ^0.9`. **Cerraría H1** vía Tauri; no alcanzable sin bump `tauri`. |
| `gtk-rs` | `gtk 0.19.0` estable; `glib 0.20`/`0.22`. **No en árbol.** |
| `glib` crates.io | `max_stable 0.22.11`; `patched >=0.20.0`. **No en árbol.** |
| `cargo audit` (re-scan tras parches) | `glib 0.18.5 RUSTSEC-2024-0429 unsound`, `Solution Upgrade >=0.20.0`. **0 vulnerabilidades.** |
| Dependabot #1 | sigue `open`, `glib =0.18.5`. **No cerrado.** |

**Conclusión:** H1 **sigue bloqueado por upstream** hasta un bump de Tauri/gtk-rs; **no hay parche in-range**. La
premisa "nadie llama `VariantStrIter`" sigue verificada. **No accionable ahora; hay que esperar** a `tauri 2.13.0`+
(+ Rust 1.92 + plan + aprobación) **o** una `wry`/`tauri` que pine `gtk-rs 0.19+` **o** descarte manual en UI.
**Todo de proyecto actualizado** (id `fca14c47-...`, sigue sin completar; re-evaluar el 2026-11-24 → hoy y la
disponibilidad de `tauri 2.13.0`).

---

## Parches aplicados (seguros, patch/minor **dentro de rango**, puerta verde)

Solo `src-tauri/Cargo.lock`. **No** se tocan `Cargo.toml`, `package.json`, `pnpm-lock.yaml`, CSP, `capabilities/`.
**No** `tauri`/`tauri-*`/`tao`/`gtk*`/`glib*`/`webkit*`/`tauri-plugin-*`/`sha2(app)`. **No npm.**

| Crate | Antes → Después | | Crate | Antes → Después |
| --- | --- | --- | --- | --- |
| `anyhow` | 1.0.104 → 1.0.105 | | `jiff-static` | 1.0.1 → 1.0.3 |
| `brotli-decompressor` | 6.3.2 → 6.4.0 | | `plist` | 1.10.4 → 1.10.5 |
| `cc` | 1.11.3 → 1.12.0 | | `sha2` (transitiva 0.11) | 0.11.1 → 0.11.2 |
| `constant_time_eq` | 0.6.1 → 0.6.2 | | `toml` | 1.2.1+spec-1.1.0 → 1.2.3+spec-1.1.0 |
| `cookie` | 0.18.2 → 0.18.3 | | `toml_edit` | 0.25.19+spec-1.1.0 → 0.25.21+spec-1.1.0 |
| `crc32fast` | 1.5.5 → 1.5.6 | | `toml_parser` | 1.1.5+spec-1.1.0 → 1.1.7+spec-1.1.0 |
| `find-msvc-tools` | 0.1.15 → 0.1.16 | | `zip` | 9.8.1 → 9.9.0 |
| `hashbrown` | 0.17.1 → 0.17.2 | | `zlib-rs` | 0.6.8 → 0.6.9 |
| `hyper` | 1.12.0 → 1.13.0 | | | |
| `ipnet` | 2.12.2 → 2.12.3 | | | |
| `jiff` | 1.0.1 → 1.0.3 | | | |
| `jiff-core` | 1.0.1 → 1.0.2 | | | |

Notas: `constant_time_eq 0.6.2` lo usa `zip`←`tauri-plugin-updater`;
`zip 9.9.0`; `sha2 0.11.x` transitiva ≠ `sha2 0.10.9` directa de la app (sin tocar). `glib` **0.18.5 sin cambio**.
**No** se aplicó `wry 0.57.3→0.57.4` (Tauri-runtime; in-range, propuesto), `wry→0.58.2`, `dom_query 0.29→0.30` (solo llega con `wry 0.57.4`), `tauri→2.13.0`, ni `@babel/runtime 7→8` (revertido; no se aplica `pnpm update` a secas).

---

## Propuestas (**no aplicadas**, requieren aprobación; si piden plan, se para y se propone)

- **P1 — Bump de Tauri (cerrar H1).** `tauri 2.12.7 → 2.13.0` (+ `tauri-build/codegen/macros → 2.8.0`, `tauri-plugin 2.8.0`,
  `tauri-runtime(-wry) → 2.13.0`, `tauri-utils → 2.11.0`, `wry → 0.58.2`, `tao → 0.38`, `gtk-rs → 0.19`/`glib → 0.20`,
  `webkit2gtk → 3`, `@tauri-apps/api → 2.13.0`, `@tauri-apps/cli → 2.13.0`, plugins npm/cargo alineados), **+ Rust
  toolchain 1.92**. Cierra `RUSTSEC-2024-0429`. Cambio de Tauri + major transitivos + lockfile + re-build Linux/Win/macOS
  + re-test GUI/CSP/IPC + `cargo test/clippy` + `pnpm check/build`. **Requiere aprobación + plan.** Mientras tanto H1 se acepta.
- **P2 — `sha2` app `0.10.9 → 0.11.2`.** major; no en rango `sha2="0.10"`; revisar API; gate. **Requiere aprobación.**
- **P3 — `@opencode/client 2.3.2 → 2.4.2`.** minor; servidor opencode v2.4.2; re-verificar protocolo PTY/ticket v2.3.0;
  gate + test terminal. **Requiere aprobación.** (Si cambió API de `connect-token`, ajustar `TerminalGateway`.)
- **P4 — npm dev patch/minor fuera de rango** (`@types/react`, `vitest`, `@vitest/coverage-v8`, `oxlint`, `oxfmt`, `vite`).
  exact-pinned; **requieren aprobación**; nada de seguridad conocida. `rollup-plugin-visualizer → 7` major: **no**.
- **P5 — Cargo informativos.** `chrono`, `proc-macro-error`, `zbus_names`, `zvariant`, `zvariant_derive` sin fix;
  vigilar upstream / cerrar con P1. **No accionable.**
- **P6 — Administrativo (no código).** Persona descarta alerta `glib` en UI como *vulnerable code not in execute path*
  (scope `security_events`); revisar Dependabot/CodeQL; rotar `RELEASE_PLEASE_TOKEN`; guardar `updater.key(+password)`;
  GHAS opcional. **No se hace aquí.**
- **CSP/capabilities:** cualquier cambio futuro debe **estrechar**, nunca relajar; revisión conjunta `frame-src` +
  allowlist si algún día preview remoto. **No propuesto.** (`docs/seguridad.md`.)

---

## Puerta de cierre (ejecutada aquí, verde)

- `pnpm check` → `check:layers`, typecheck, `oxlint`, `oxfmt --check`, **vitest 913 passed / 95 files**.
- `pnpm build` → `tsc && vite build`, OK (chunk ~500,38 kB, aviso informativo de tamaño; no error).
- `cd src-tauri && cargo test --locked` → **131 passed, 2 ignored** (3 suites). (También `cargo test` sin `--locked`.)
- `cd src-tauri && cargo clippy --all-targets --locked -- -D warnings` → **limpio**. (`clippy` disponible.)
- `pnpm install --frozen-lockfile` OK. (npm lockfile sin cambios.)
- `cargo audit` **0 vulnerabilidades**; `pnpm audit` **0**; `cargo update --dry-run` revisado; `cargo tree -i glib` revisado.
- `cargo fmt --check` no requerido por la puerta del usuario pero no se ha tocado Rust; `clippy` limpio. **No commitea.**

---

## Comandos ejecutados (evidencia reproducible)

```bash
# contexto
cat docs/seguridad.md SECURITY.md docs/releases.md docs/handoff.md
cat src-tauri/tauri.conf.json src-tauri/capabilities/default.json src-tauri/Cargo.toml package.json

# glib / árbol Rust
cd src-tauri
cargo tree -i glib
cargo tree -i glib --target all
cargo tree -i <crate>   # chrono, proc-macro-error, zbus_names, zvariant, zvariant_derive, constant_time_eq, wry, serde_with, dom_query, sha2...
cargo metadata --format-version 1 --locked   # versiones Tauri/wry/tao/gtk-rs/glib/webkit2gtk...
cargo update --dry-run [--verbose]           # (no modifica)
cargo update -p <crate>                       # SOLO in-range; excluye tauri*/wry/tao/gtk*/glib*/webkit*/sha2-app
cargo update -p wry@0.57.3                    # ENSAYADO →0.57.4 y REVERTIDO (Tauri-runtime; no aplicado)
# app no usa glib; sin `array_iter_str`/`VariantStrIter` en app ni en ~/.cargo/registry

# cargo-audit (NO estaba instalado; instalado localmente, no toca el repo)
cargo install cargo-audit --locked            # v0.23.0
cd src-tauri && cargo audit                    # RUSTSEC db 1571; 541 crates; 0 vulns; 6 warnings

# npm
pnpm audit                                     # sin vulnerabilidades
pnpm outdated                                  # (exit 1 si hay outdated)
pnpm update                                    # ENSAYADO; revertido: hacía @babel/runtime 7→8; no aplicado
pnpm install --frozen-lockfile

# GitHub Dependabot
gh auth status
gh api repos/RoberPombo/OpenTemplates -q '{private,visibility,name}'
gh api repos/RoberPombo/OpenTemplates/dependabot/alerts --paginate

# crates.io (latest / deps) — curl -sA '...' https://crates.io/api/v1/crates/<crate>[/<ver>/dependencies]
# glib max 0.22.11 · tauri max 2.13.0(rust 1.92) · wry max 0.58.2 · gtk max 0.19.0 · webkit2gtk max 3.0.0

# puerta
pnpm check && pnpm build
cd src-tauri && cargo test --locked && cargo clippy --all-targets --locked -- -D warnings
```

**Nota `cargo audit` inicial:** no estaba instalado (`cargo audit` → no encontrado). El usuario lo condicionó a
"si está instalado"; se **instaló** `cargo-audit 0.23.0` en `~/.cargo` (no modifica el repo) y se ejecutó.
`security-audit.yml` en CI ya hace `cargo install cargo-audit --locked` + `cargo audit --file src-tauri/Cargo.lock`.

---

## Pendiente / no verificado aquí

- **CSP app + `connect-src` + frame + preview remoto + `capabilities` no verificados GUI** (CI no puede; sandbox no abre
  ventana: `GLib-GIO-ERROR ... antialiasing`, `snap ... __libc_pthread_init`, `pnpm tauri dev` compila). Pasos manuales
  `docs/seguridad.md`, checklist `docs/verificacion-manual-paridad.md` (V-WAY-01/V-SEL-01...). **No contar como verificado.**
- **No commiteado, no publicado.** Convención (si se commitea con permiso): commit en español prefijo convencional,
  p. ej. `chore(deps): actualizar Cargo.lock con parches seguros` + `docs(seguridad): auditoría 2026-11-29`.
- **`docs/seguridad.md` no se ha modificado** (tampoco CSP/capabilities); **`SECURITY.md` no se ha modificado**;
  **`docs/releases.md` no se ha modificado**. Solo `docs/auditoria-seguridad-2026-11-29.md` (nuevo) + `src-tauri/Cargo.lock`.
- **Todo `glib` actualizado** (id `fca14c47-dd85-46d6-b0ac-e6723f224d51`, sigue abierto; ver `docs/seguridad.md` condiciones).
- **`docs/handoff.md` actualizado** con sección de esta entrega.
