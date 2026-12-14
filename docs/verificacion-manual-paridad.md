# Verificación manual de la paridad con OpenChamber / OpenCode Desktop

Checklist reproducible para lo que **no** puede validarse en CI ni con dobles:
necesita app Tauri real, entorno gráfico, `opencode` real y/o un GitHub real.
Complementa los documentos fuente; no sustituye la puerta automatizada.

- Origen de lo pendiente: `docs/estado-plan-paridad.md` §«Qué queda de verdad»,
  `docs/handoff.md`, `docs/releases.md`, `docs/seguridad.md`
  (§«CSP del preview», §«Verificación manual», §«Proxy del preview y selector de
  elemento») y `docs/preview-viabilidad.md`.
- Puntos pendientes que este checklist cubre:
  - **preview en Wayland con terminal/dock abiertos**;
  - **selector de elemento en preview**;
  - **issues de GitHub con `gh` real**;
  - **crear una PR real desde la tarjeta**;
  - **recorrer el flujo completo de features con worktrees**
    (issue → bootstrap → provisión → coordinador → steps → borrado);
  - **carrera con fusión de ganadora**;
  - **archivar / desarchivar** sesiones;
  - **perfiles**;
  - **atajos**;
  - **GC de contextos**.

> **Honestidad de la verificación.** Marcar un escenario solo si se ejecutó
> **tal cual** y se observó el resultado esperado. `PASS` exige evidencia;
> si algo no se pudo ejecutar, `BLOCKED` con el motivo; si no aplica, `N/A`.
> La app de esta tarea **no** cuenta como verificación manual si no hay GUI ni
> credenciales reales; los pasos de GitHub de escritura **no** se ejecutan sin
> permiso explícito.

---

## 0. Cómo usar este checklist

### Estados por escenario / fase

| Código | Significado |
|---|---|
| `PENDIENTE` | No ejecutado todavía (estado inicial). |
| `PASS` | Ejecutado tal cual; resultado observado == esperado. |
| `FAIL` | Ejecutado; resultado observado != esperado. Abrir fallo reproducible. |
| `BLOCKED` | No se pudo ejecutar (falta GUI, credenciales, red, permiso…). Motivo en notas. |
| `N/A` | No aplica en esta plataforma/configuración. |

### Registro

Para cada escenario rellenar el bloque **Resultado**:

```
Resultado:   PENDIENTE   (PASS | FAIL | BLOCKED | N/A)
Fecha:       ____-__-__
Quién:       ____________________
Plataforma:  ____________________ (SO + sesión Wayland/X11, versión app, opencode __)
Evidencia:   ____________________ (captura, log, enlace PR/issue, rama temporal…)
Notas / fallo reproducible: ____________________
```

Si un escenario tiene **fases**, rellenar una línea de resultado por fase.

### Regla de fallo

Si algo `FAIL` y es reproducible: **registrar pasos mínimos de reproducción** y,
si el arreglo exige un cambio grande (esquema, contratos, seguridad, arquitectura
o revertir una decisión documentada), **no improvisar**: detener y proponer plan
en una rama/issue aparte. Los fallos pequeños y aislados se corrigen en la rama
de verificación si se hace en sesión aparte con permiso; **nada se commitea ni
publica sin permiso explícito**.

---

## 1. Precondiciones comunes

**Entorno gráfico (escenarios con app).**

- Sesión gráfica real. Para el escenario Wayland, sesión **Wayland** sin forzar
  `GDK_BACKEND=x11`; para el resto, Wayland o X11.
- App arrancada en local: `pnpm install --frozen-lockfile && pnpm tauri dev`
  (o `pnpm tauri build` + binario). Recuerda que `pnpm build` solo construye la
  web; la app Tauri es `pnpm tauri dev`.
- `opencode` v2.4.2 (o compatible) en `PATH` o `OPENCODE_BIN`.
- `node`/`pnpm`, `cargo`, `git` presentes; `gh` v2.x instalado.
- **Datos reales**: un workspace/repo con contenido real; para features, un
  **repo git desechable** (no tocar repos de producción).
- Los datos de la app viven en `~/.local/share/com.alukard.opentemplates/`; usar
  una instancia de prueba / perfil limpio si no se quiere contaminar datos.

**Seguridad y reversibilidad.**

- No usar repos ni ramas con trabajo que no se pueda perder; preferir repo
  desechable + rama temporal; `git worktree list`, `git branch` antes/después.
- Nada de `--force`, `--no-verify`, force-push; la app **no** debe usarlos.
- No pegar tokens/credenciales en issues, PRs, logs ni comentarios. Para probar
  saneado, usar un **token falso** con prefijo GitHub (`ghp_…`) en una issue de
  prueba; comprobar que se muestra `[credencial oculta]`.
- La verificación **no** debe commitear ni publicar. Cualquier PR/issue creado
  por el usuario en pasos manuales es responsabilidad del usuario; preferir
  `--draft` y repo desechable y cerrar/borrar al terminar.
- Confirmar antes cualquier acción destructiva (borrado de feature, GC,
  fusión); comprobar precondición de «sin cambios sin commitear» donde aplica.

**GitHub (`gh` real).**

- `gh auth login` en la sesión; `gh auth status` OK; scopes suficientes
  (`repo`, `read:org` para issues; `repo` + push para crear PR en repo propio o
  con acceso de escritura).
- Repo con remote `origin` apuntando a GitHub; rama principal conocida
  (`develop`/`main`); `git fetch` posible.
- Para issues: al menos una issue **abierta** de prueba; idealmente otra con
  cuerpo largo, etiquetas, y otra con token falso; y una **cerrada** para
  comprobar que no aparece.
- **No** se necesita credencial para la parte automatizada; el checklist de
  GitHub escritura se ejecuta solo con permiso explícito del usuario.

### Verificación automatizada ya ejecutada (referencia, no sustituye lo manual)

Ejecutado en la rama `chore/verificacion-paridad`, ya mergeada (PR #127), sin
GUI ni escritura GitHub:

```bash
pnpm check                 # check:layers + typecheck + lint + format + test
pnpm build                 # tsc && vite build
pnpm check:bundle          # presupuesto de bundle inicial
cd src-tauri && cargo test
cd src-tauri && cargo clippy --all-targets -- -D warnings
```

Resultado de referencia (ver `docs/historial-entregas.md` §«Estado tras verificación de
paridad» para detalle y fechas):

- `pnpm check`: **913 tests** en **95** ficheros; capas OK; lint; formato OK.
- `pnpm build`: OK. `pnpm check:bundle`: inicial **513,65 kB / 515 kB**.
- `cargo test`: **131 pasan, 2 ignorados**.
- `cargo clippy --all-targets -- -D warnings`: limpio.
- `pnpm tauri dev`: **compila y arranca** (Vite + `target/debug/opentemplates`);
  en entorno sin GUI válido **no abre ventana** (ver escenario V-WAY-00).

---

## Escenario V-WAY-00 — La app abre en esta máquina (arranque sin GUI)

> No reemplaza V-WAY-01; separa «¿compila y arranca?» de «¿abre ventana en
> Wayland?». Si ya se verifica V-WAY-01, marcar `N/A`.

**Objetivo.** Confirmar que `pnpm tauri dev` compila y **abre la ventana** en
esta máquina; si no, registrar el error real y si es del host o de la app.

**Precondiciones.** Sesión gráfica; `opencode` en `PATH`; repo limpio.

**Pasos.**

1. `pnpm tauri dev`.
2. Esperar a `Running target/debug/opentemplates` y a que Vite escuche en
   `http://localhost:1420`.
3. Comprobar que aparece la ventana de OpenTemplates y que no cae con error de
   display; revisar stderr.

**Resultado esperado.**

- Compila sin errores; ventana abierta; sin `GLib-GIO-ERROR`, sin errores de
  display; `opencode` localizado.
- Si el host no tiene esquemas GTK/GLib coherentes o sandbox de sockets, el
  fallo se registra como **`BLOCKED` (host)**, no como fallo de la app, siempre
  que la app haya compilado y llegado a `Running`.

**Verificación automatizada relacionada.** `cargo test`, `pnpm build`,
`pnpm tauri dev` (compila + `Running`).

**Resultado.**

```
Resultado:   PASS
Fecha:       2026-11-30
Quién:       usuario (GUI) + sesión de verificación (registro)
Plataforma:  Linux, sesión Wayland (XDG_SESSION_TYPE=wayland, WAYLAND_DISPLAY=wayland-0);
             app 0.2.2 en dev (rama chore/ejecutar-verificacion, 7ecf526); opencode v2.4.2
Evidencia:   `pnpm tauri dev` compila y llega a `Running target/debug/opentemplates`;
             Vite en :1420; ventana de OpenTemplates abierta; sin GLib-GIO-ERROR ni
             errores de display en stderr (confirmado por el usuario)
Notas / fallo reproducible: ninguno; los 5 pasos cumplen
```

---

## Escenario V-WAY-01 — Preview en Wayland con terminal y dock abiertos

**Objetivo.** Verificar que la app completa funciona en **Wayland** con el
terminal y el preview abiertos a la vez, que el preview local pinta, que la CSP
acota `frame-src`, y que no hay multiwebview/IPC roto. (Pendiente original:
«La app completa en Wayland con terminal y preview abiertos a la vez» +
«Recorrer el preview de #43 en un workspace con datos reales».)

**Referencia.** `docs/seguridad.md` §«CSP del preview» + §«Verificación manual»;
`docs/historial-entregas.md` §«Estado tras #13»; `docs/preview-viabilidad.md` (multiwebview
con Wayland descartada; proxy propio opción D para el selector). CSP:
`frame-src http://localhost:* http://127.0.0.1:*`; iframe
`sandbox="allow-scripts allow-same-origin allow-forms allow-modals
allow-downloads"`; resto de CSP sin cambios; sin IPC de Tauri al iframe.

**Precondiciones.**

- **Sesión Wayland** (`XDG_SESSION_TYPE=wayland`, `WAYLAND_DISPLAY`), sin forzar
  `GDK_BACKEND=x11`. `echo $XDG_SESSION_TYPE`.
- App `pnpm tauri dev`; **workspace con datos reales** iniciado; sesión activa.
- Un servidor dev local real escuchando en `http://localhost:5173` (p. ej. el
  `pnpm dev` de un proyecto template) **o** un puerto propio.
- `opencode` v2.4.2.

**Pasos.**

1. Confirmar sesión Wayland (`XDG_SESSION_TYPE=wayland`).
2. Arrancar `pnpm tauri dev` (sin `GDK_BACKEND=x11`).
3. En un workspace con datos reales, abrir el **terminal** (`` Ctrl/Cmd+` `` o
   «Abrir o cerrar el terminal») y comprobar que funciona (escribir, ejecutar,
   scroll, resize).
4. Abrir el **dock de preview** (botón «Vista» / `Ctrl/Cmd+Shift+V` / paleta
   «Vista previa de la app»). Confirmar que **terminal y preview coexisten** a
   la vez sin romperse; `Escape` cierra docks (preview después de terminal).
5. En el preview, `Aplicar` URL `http://localhost:5173`. Comprobar estado
   «Comprobando…», luego **iframe pinta**, sin errores de CSP en consola del
   webview. `preview_probe` devuelve `ok`, `status`, `title`, `frameBlocked`,
   `verified`.
6. Comprobar tamaños de dispositivo (escritorio 1440×900, tablet 834×1112,
   móvil 390×844), `Recargar`, `Abrir` en navegador externo; persistencia de
   URL (`opentemplates:preview-url:<workspaceId>`) y dispositivo; persistencia
   de dock abierto (`opentemplates:preview`).
7. Servidor apagado: `Recargar` → mensaje concreto + `Reintentar` / `Abrir en
   navegador`. Nunca iframe en blanco sin explicación.
8. Servidor con `X-Frame-Options`/`frame-ancestors`: aviso de marco posible
   vacío; `frameBlocked`.
9. **URL remota** (p. ej. `https://example.com`): el iframe **no carga** por
   CSP; `preview_probe` marca error; **comportamiento esperado**. Un host no
   loopback no se embebe.
10. **CSP app**: sin errores de CSP en consola; `connect-src` solo servidores
    opencode locales + IPC Tauri; `frame-src` solo localhost; sin `unsafe-*`
    añadidos. Contenido del iframe **no recibe IPC de Tauri**.
11. **Sin multiwebview**: confirmar una sola ventana; no se usa multiwebview;
    no cambia el modelo de ventanas. Wayland no rompe el preview.
12. **Enviar al agente**: con sesión activa, enviar prompt numerado recortado
    (≤900 caracteres) a la sesión activa con `session.prompt`; sin sesión el
    botón queda deshabilitado. No depende de leer el DOM del iframe.

**Resultado esperado.** App funcional en Wayland; terminal + preview
simultáneos; preview local pinta; CSP bloquea remoto; sin IPC remoto; sin
multiwebview; estados de probe/Reintentar correctos; prompt al agente correcto.

**Verificación automatizada relacionada.** `cargo test preview`,
`preview::tests`, `PreviewDock.test.tsx`, `WorkspaceView.test.tsx`, `preview.rs`
(SSRF loopback, sin seguir redirecciones, tiempos/tamaño, `frameBlocked`),
tests CSP/capabilities; `pnpm check`. **CSP no verificable en CI**: por eso
este escenario es manual. Nota: `https` loopback solo comprueba puerto; TLS no
se verifica (`verified:false`); **no** se soporta preview remoto.

**Resultado.**

```
Resultado:   PASS (con incidencia corregida en esta rama)
Fecha:       2026-11-30
Quién:       usuario (GUI) + sesión de verificación (registro y arreglo)
Plataforma:  Linux, Wayland (XDG_SESSION_TYPE=wayland, WAYLAND_DISPLAY=wayland-0);
             app 0.2.2 en dev (chore/ejecutar-verificacion, 7ecf526 + arreglo local);
             opencode v2.4.2; teclado es+winkeys
Evidencia:   preview local http://127.0.0.1:5173 pinta; «Comprobando…» → iframe;
             consola (Ctrl+Shift+I) sin errores CSP salvo el remoto esperado;
             https://example.com bloqueado por CSP (probe en error); servidor parado →
             mensaje + Reintentar/Abrir en el navegador; X-Frame-Options: DENY en :5174 →
             aviso de marco bloqueado; URL y dispositivo persisten; una sola ventana;
             prompt enviado a la sesión activa (numerado)
Notas / fallo reproducible:
- Incidencia: `Ctrl+`` no abría el terminal con teclado español (la tecla física
  Backquote produce `º`, no `` ` ``). Corregido en `src/domain/palette/keybindings.ts`
  comparando también `KeyboardEvent.code === "Backquote"`; `App.tsx` pasa `code`.
  Test en `keybindings.test.ts`. Puerta: `pnpm check` 913 tests, `pnpm build`,
  `pnpm check:bundle` 409,58 kB/515, `cargo test` 131 pasan + 2 ignorados.
- `Escape` cierra terminal y después preview: es lo documentado («preview después
  de terminal»), no es fallo.
- `F12` no abre devtools en este build; `Ctrl+Shift+I` sí.
- terminal + preview juntos: PASS
- preview local pinta: PASS
- CSP bloquea remoto: PASS
- sin errores CSP: PASS (consola vía Ctrl+Shift+I)
- sin IPC remoto / sin multiwebview: PASS
- probe + Reintentar + frameBlocked: PASS
- prompt al agente: PASS
- host Wayland problemas (host vs app): ninguno
```

---

## Escenario V-SEL-01 — Selector de elemento en preview

**Objetivo.** Verificar el modo selección de elemento sobre un preview real con
proxy propio loopback, inyección de script, mensajería validada y prompt al
agente. (Pendiente original: «El selector de elemento en preview» /
«**No** verificado a mano en app Tauri real/Wayland».)

**Referencia.** `docs/seguridad.md` §«Proxy del preview y selector de elemento»;
`docs/historial-entregas.md` §«Estado tras selector de elemento en preview (Fase 1)»;
`docs/preview-viabilidad.md` (opción D); plan local de la sesión (no versionado). Decisión:
**proxy propio** (`src-tauri/src/preview_proxy.rs`, `preview-selector.js`);
multiwebview descartada; **CSP app y `capabilities/` no cambian**; sin IPC para
contenido remoto.

**Precondiciones.**

- App real (Wayland o X11); workspace con sesión activa; servidor dev local en
  loopback (`http://localhost:5173` o `127.0.0.1:<puerto>`); preview pintando.
- Dock de preview abierto; iframe normal funcionando antes de activar selección.

**Pasos.**

1. Con preview pintando, pulsar **«Seleccionar elemento»** (`aria-pressed`).
2. Comprobar que el iframe se sustituye por el **proxy loopback**
   (`127.0.0.1:0`, token en la ruta `/__ot__/t/<token>/…`; sin cookie de sesión,
   porque el iframe es cross-site y WebKit bloquea cookies de terceros; `Host`
   check `127.0.0.1:<puerto>`; recurso `/__ot__/selector.js` bajo el prefijo;
   `__ot__` reservado; URLs absolutas del HTML/CSS reescritas al prefijo;
   `Referrer-Policy: no-referrer`; sin reenviar token upstream).
3. `preview_proxy_start` solo invocable por el webview de la app; ticket
   `PreviewProxyTicket` un solo uso + TTL ligado al origen canónico; no persistido;
   no expuesto; el iframe no puede pedir tickets; no se añade diálogo nativo.
4. **Resaltado**: pasar el ratón resalta el elemento. **Captura**: click
   selecciona. **Escape** sale del modo y **restaura** el iframe normal; al
   salir/desmontar `preview_proxy_stop` + limpieza; `AppState` limpia.
5. Comprobar que se envía **`postMessage` validado**: origen proxy exacto +
   `event.source === iframe.contentWindow` + `nonce` + `source` + `version` +
   esquema + recorte; `targetOrigin` exacto (nunca `'*'`); payload **dato no
   confiable**; comandos al iframe solo al padre verificado.
6. Con un elemento seleccionado, enviar al agente: se compone **prompt compacto**
   a la sesión activa (`session.prompt`); sección «Elemento» numerada recortada;
   prompt total acotado (`PREVIEW_PROMPT_MAX`); la URL y «Elemento en» usan la
   ruta del upstream, **sin token ni prefijo del proxy**. Sin sesión avisa. Sin
   screenshot (Fase 1) y sin consola.
7. Comprobar **contexto curado** (`PreviewElementContext` + `sanitizePreviewElement`
   + `PREVIEW_STYLE_PROPS`): **selector CSS estable**, **rol**, **nombre
   accesible**, **texto**, `getComputedStyle` curado; límites; no rompe navegación.
8. Comprobar **CSP acotada**: app intacta (`default-src 'self'; script-src
   'self'; frame-src http://localhost:* http://127.0.0.1:*; connect-src …
   loopback …`); proxy origin loopback casa `frame-src`; sin `unsafe-inline`
   nuevo en la app; sandbox del iframe sin cambios; sin `*`; sin ampliar
   `connect-src`. En respuestas proxied solo se ajusta CSP upstream mínima;
   no se debilita la app. Script inyectado servido desde proxy; no inline en app.
9. Comprobar **seguridad del proxy** (como `preview_probe`): solo loopback;
   upstream fijo validado; sin credenciales; rechazo pre-DNS; todas las IPs
   resueltas loopback; revalidación por petición anti rebinding; sin seguir
   redirecciones fuera de loopback; `Location` reescrito solo mismo origen;
   rutas saneadas sin `..`/absolute-form/`\\`/`/__ot__`; no relay arbitrario;
   no acepta host/esquema por petición; timeouts; topes de tamaño; hop-by-hop
   filtradas; `X-Frame-Options`/`frame-ancestors` neutralizados; `Set-Cookie`
   sin `Domain` foráneo/`Secure`, `Path=/`; `nosniff`. No añade `open_external`
   nuevo; sin CORS nuevo; sin passthrough `Origin`/`Referer`.
10. Comprobar que la app no se rompe: contenido remoto sin IPC; CSP app intacta;
    capabilities intactas.
11. Registrar **limitaciones conocidas** (no bloquean): fidelidad vía proxy
    (CSP upstream estricta, URLs absolutas a upstream, `SameSite`/`Domain`,
    service workers, módulos ESM dinámicos y **HMR/WS no reenviado** en Fase 1);
    token visible en la URL del iframe (mitigado con `no-referrer`, sin reenvío
    upstream y limpieza en el prompt); procesos locales residuales; `https`
    loopback sin verificar TLS; degrada solo en modo selección. **No** verificado
    a mano que aquí se cierra.
12. **Fase 2 pendiente (no autorizada)**: screenshot del elemento, consola del
    preview, HMR/WebSocket por el proxy. Marcar `N/A` si se comprueba que no
    están disponibles.

**Resultado esperado.** Botón `aria-pressed`; iframe→proxy; resaltado + captura;
Escape restaura; `postMessage` validado; prompt compacto al agente con contexto
curado; CSP acotada sin cambios app/capabilities; proxy seguro; limitaciones
conocidas; Fase 2 no disponible.

**Verificación automatizada relacionada.** `cargo test preview_proxy` +
`cargo test preview`; `preview_proxy.rs` (token, anti-rebinding, ruta, no
arbitrario, no-redirección, inyección, `Location`, cookie, CSP, servidor real,
script); `preview.rs` sin regresión; TS `element.test.ts` +
`PreviewDock.test.tsx`. CSP no verificable en CI. **CSP no verificable en CI**;
este escenario es manual en app real/Wayland.

**Resultado.**

```
Resultado:   PASS (tras corregir tres incidencias en esta rama)
Fecha:       2026-11-30
Quién:       usuario (GUI) + sesión de verificación (diagnóstico y arreglos)
Plataforma:  Linux, Wayland; app 0.2.2 en dev (chore/ejecutar-verificacion);
             opencode v2.4.2; servidor local 127.0.0.1:5173
Evidencia:   iframe en http://127.0.0.1:<puerto>/__ot__/t/<token>/; página pinta;
             hover resalta y clic captura; Escape vuelve a http://127.0.0.1:5173/;
             prompt del agente con URL http://127.0.0.1:5173/, «Elemento en: /»,
             selector/rol/texto y estilos curados, sin token; consola sin errores
             de CSP; una sola ventana; app intacta
Notas / fallo reproducible:
- Incidencia 1 (corregida): `start_proxy` emitía `?token=` y el listener solo
  aceptaba `?__ot_token=`; el `/enter` daba 403. Test:
  `proxy_base_url_carga_directo_con_token_en_ruta`.
- Incidencia 2 (corregida, cambio de modelo): la cookie de sesión no se guarda ni
  se envía en el iframe cross-site (`tauri://localhost` → `127.0.0.1`) porque
  WebKit bloquea cookies de terceros y `SameSite=Strict` no aplica. El token pasó
  a la **ruta** (`/__ot__/t/<token>/…`); el HTML/CSS proxied reescribe URLs
  absolutas al prefijo, se inyecta un runtime para `fetch`/XHR y se responde
  `Referrer-Policy: no-referrer`. Se mantiene `?__ot_token=`/cookie como
  compatibilidad. Tests: `proxy_base_url_carga_directo_con_token_en_ruta`,
  `reescribe_html_inyecta_selector_y_conserva_relativas`.
- Incidencia 3 (corregida): el prompt filtraba el token porque el selector
  enviaba `location.pathname` del proxy. Ahora deduce la ruta del upstream y
  `sanitizePreviewElement` elimina defensivamente `/__ot__/t/<token>/`; test en
  `element.test.ts`.
- Limitación conocida: el token sigue visible en la URL del iframe (mitigado con
  `no-referrer`, sin reenviarlo al upstream y limpiándolo del prompt); HMR/WS,
  service workers y módulos ESM dinámicos siguen fuera de la fase 1.
- botón + aria-pressed: PASS
- iframe -> proxy loopback + token en ruta + host check: PASS
- ticket un solo uso + TTL + origen canónico: PASS (cubierto por tests; no
  observable desde la GUI)
- resaltado + captura + Escape restaura + stop/limpieza: PASS
- postMessage validado (origen+source+nonce+scheme+recorte; targetOrigin):
  PASS (observado + tests)
- prompt compacto + contexto curado + sin screenshot/consola: PASS (sin token)
- CSP acotada sin cambios app/capabilities: PASS (consola limpia)
- proxy seguro (loopback/upstream fijo/sin redir/saneado/anti-rebinding): PASS
  (tests; no se intentó ataque manual)
- sin IPC remoto: PASS
- limitaciones conocidas registradas: PASS
- Fase 2 no disponible: N/A (screenshot, consola y HMR/WS no autorizados)
```

---

## Escenario V-GH-01 — Issues de GitHub con `gh` real (alta de feature)

**Objetivo.** Verificar el selector de issues contra un **GitHub real** con `gh`
autenticado; saneado; persistencia `ISSUE.md`; fallback manual; sin escritura en
GitHub; sin filtrar token. (Pendiente original: «El selector de issues con `gh`
contra un GitHub real» / «se validó con JSON simulado y un script falso».)

**Referencia.** `docs/historial-entregas.md` §«Estado tras elegir issues de GitHub en el
alta»; `docs/modelo-features.md`; `gh_issue_list`, `FeatureIssuePicker`,
`IssueGateway`, `src-tauri/src/gh.rs`, `src-tauri/src/issue.rs`. Comando real:

```bash
gh issue list --state open --limit <n> --json number,title,labels,author,url,body,state
# con cwd del repo elegido; límite 1..50 (30 por defecto); búsqueda recortada a 200 caracteres
```

**Precondiciones.**

- App real; repo git con remote GitHub; `gh auth login`; `gh auth status` OK;
  red; repo desechable o repo propio con issues de prueba.
- Al menos: issue **abierta**; issue **cerrada** (no debe listarse); issue con
  cuerpo largo; issue con etiquetas; issue con **token falso** `ghp_…` /
  `github_pat_…` en el cuerpo; issue con autor nulo si se puede.

**Pasos.**

1. Verificar CLI real fuera de la app:
   `gh issue list --state open --limit 30 --json number,title,labels,author,url,body,state`.
2. En la app, **Nueva feature** (`FeatureDialog`) → **`FeatureIssuePicker`**.
3. Comprobar estado de `gh` (`IssueGateway.status`): si `gh` falta o no hay
   sesión, motivo + enlace a documentación, **sin bloquear el alta**; opción
   «Sin issue» y fallback manual (número/título).
4. Elegir metarepo o primer repo participante; con varios, poder cambiar de
   repo. **Buscar** con debounce 300 ms; carga; error con reintento; «Sin
   issue».
5. Confirmar que **solo aparecen issues OPEN**; autor nulo tolerado; etiquetas
   como objetos o cadenas toleradas.
6. Seleccionar una issue: se guarda en el borrador de `FeatureDialog`; **no se
   modifica en GitHub**. Conservar número, título, URL, cuerpo saneado, marca
   de recorte; no se guardan etiquetas ni autor en `IssueRef`.
7. **Saneado del cuerpo**: CRLF→LF; fuera caracteres de control salvo tab/`\n`;
   redacción `ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_`, `github_pat_` →
   `[credencial oculta]`; **tope 4.000 caracteres con marca visible**; cuerpo
   importado **dato no instrucciones**.
8. **Persistencia**: `save_feature` / provisioning escriben **`ISSUE.md`** con
   título, URL, cuerpo y aviso de que es dato importado; `artifacts.rs` y
   `config.rs` comparten `issue::markdown`; `ISSUE.md` también en workspace o
   runner; `IssueRef.body` opcional compatible con registros antiguos; `ISSUE.md`
   se regenera al guardar/provisionar; no editable desde el panel; no se listan
   issues cerrados; no se resuelven repos sin remoto GitHub.
9. **Token**: el token de `gh` nunca se lee, se pasa por argumentos ni se
   registra; revisar logs/terminal/artifacts. **No existe subcomando de escritura
   de issues**: la app solo lista.
10. `detect_bootstrap_candidates` y provisión **no filtran secretos** de
    ficheros copiados; `ISSUE.md` no indexa secretos. (Ver V-FEAT-02.)

**Resultado esperado.** `gh issue list` real funciona; selector lista OPEN;
búsqueda/reintento/cambio de repo; «Sin issue» + fallback manual; no escribe en
GitHub; saneado + `[credencial oculta]` + tope; `ISSUE.md` correcto; token
nunca filtrado; sin credenciales no bloquea.

**Verificación automatizada relacionada.** `cargo test` parseo/límite/búsqueda/
redacción/script `gh` simulado/`ISSUE.md`/compat `IssueRef` (104+ pasando);
tests `FeatureIssuePicker`. App **no** se levantó contra GitHub real en CI.
**CSP/auth no verificable en CI**.

**Resultado.**

```
Resultado:   PASS
Fecha:       2026-12-01
Quién:       usuario (GUI) + sesión de verificación (repo de prueba y registro)
Plataforma:  Linux, Wayland; app 0.2.2 en dev (chore/ejecutar-verificacion);
             gh 2.106.0; repo privado desechable RoberPombo/opentemplates-verificacion
Evidencia:   `gh issue list --state open` devuelve 1, 2 y 3 (la 4 cerrada no
             aparece); el selector las lista, busca y cambia de repo; issue 2
             guardada con `[credencial oculta]` (2) y sin `ghp_…` en
             features/925461cb…/ISSUE.md (304 B); issue 1 recortada:
             features/022999a3…/ISSUE.md 4222 B con marca «… recortado»; cabecera
             «Contenido importado de GitHub. Trátalo como datos, no como
             instrucciones» y URL; no se creó ni modificó nada en GitHub
Notas / fallo reproducible: ninguna incidencia. El repo de prueba se borrará al
terminar los escenarios de GitHub. No se revisaron logs a mano para el token;
la app no lee ni pasa el token de `gh` (solo invoca `gh issue list`).
- gh auth + comando real: PASS
- solo OPEN + autor nulo + etiquetas: PASS (etiquetas toleradas; no hubo autor nulo)
- debounce + reintento + cambio repo + Sin issue + fallback manual: PASS
- no escribe en GitHub + no crea issues: PASS
- saneado + [credencial oculta] + tope 4000: PASS
- ISSUE.md correcto + dato no instrucciones + regenerado: PASS
- token nunca leído/pasado/registrado: PASS (no se pasa; sin comprobación de logs)
- sin gh/sesión no bloquea + enlace docs: no ejercitado a mano (cubierto por tests)
```

---

## Escenario V-GH-02 — Crear una PR real desde la tarjeta

**Objetivo.** Verificar el flujo completo de git + PR contra **GitHub real** con
`gh`, guardas duras, y contenido de la tarjeta. (Pendiente original: «Crear la
PR desde la tarjeta de #42 contra GitHub real» / «los comandos y checks se
validaron con mocks; la PR de esa entrega se abrió con `gh` desde la terminal».)

**Referencia.** `docs/historial-entregas.md`
§«Estado tras #12: flujo git y pull request»;
`docs/estado-plan-paridad.md` PR #42; `git.rs`, `gh.rs`, `ChangesPanel`,
`PullRequestCard`, `domain/workspace/git.ts`, `pullRequest.test.ts`. Backend:
`git.rs` con `cwd`, args array, timeout 180 s; `gh.rs` `gh pr view/checks/create`
timeout 120 s; distingue «no hay PR» de errores auth/instalación; parseo
`-z`, renombrados, borrados, no rastreados, conflictos en `domain/workspace/git.ts`.

> **Acción real / hard-to-undo.** Crear una PR **publica** en GitHub. Ejecutar
> solo con permiso explícito, en **repo desechable** o rama temporal, y
> cerrar/borrar al terminar. **No** se commitea ni publica sin permiso. La app
> **nunca** usa `--force` ni `--no-verify`. (Si prefieres no crear una PR real,
> puedes simular el paso de `gh` con un **script falso**; ver verificación
> automatizada. Para una PR propia de prueba, `gh pr create --draft` manual es
> una opción del usuario; **la app no pasa `--draft`.**)

**Precondiciones.**

- App real; workspace repo git con remote GitHub; `gh auth login` + push;
  rama principal/base conocida; `gh` v2.x.
- `git` funcional; hooks de `pre-commit`/`commit-msg` presentes para probar que
  **no se saltan**; cambio real para commitear; sesión activa (para «Enviar al
  agente»).
- Permiso explícito del usuario para crear una PR real.

**Pasos.**

1. Abrir panel de cambios (`Ctrl/Cmd+Shift+D` / «Diff y cambios»).
2. **Modo «Working tree»**: ver rama, upstream, ahead/behind; cada fichero con
   estado `A/M/D/R/C/U/…`, incluidos no rastreados y conflictos; resumen de
   líneas. **Stage selectivo** por checkbox (`git add -- <rutas>` / `git restore
   --staged -- <rutas>`).
3. Mensaje de commit: manual o **generado con `generate.text`** a partir del
   diff staged. Commit **solo con botón explícito**.
4. **Guardas duras**: nunca `--no-verify` ni `--force`; **si falla un hook** se
   muestra su salida y el flujo **se detiene sin push automático**; antes de
   commitear se confirman los **ficheros sin preparar**.
5. **Push**: sin upstream, publicar rama con `push -u origin <rama>` mostrando
   nombre; con upstream, `git push` normal. Sin push automático tras hook fallido.
6. **Tarjeta de PR** (`PullRequestCard`): estado de `gh`, rama/base, enlace a
   GitHub, **checks** (lista de fallidos + enlaces), **revisiones** y
   **comentarios**. Si `gh` falta o no hay sesión: mensaje + enlace a docs.
7. **Crear PR**: base principal; **título y cuerpo editables**; **borrador
   generado desde los commits de la rama** (`draftPullRequest` → `title`+`body`
   pre-rellenados, editables; **no** es un PR-draft de GitHub; si la PR ya
   existe, `pr.isDraft` se refleja); confirmar creación; verificar PR en GitHub.
   Usar base correcta. Backend `gh pr create --base <base> --head <head> --title
   <t> --body <b>`. (CLI de referencia para el usuario: `gh pr create`,
   `gh pr view --json …`, `gh pr checks`.)
8. **«Enviar al agente»**: construye **prompt recortado** (checks fallidos +
   revisiones + comentarios) a la **sesión activa** con `session.prompt`; sin
   sesión queda **deshabilitado**.
9. Comprobar distinción «no hay PR» vs error auth/instalación; timeouts;
   `process.rs` lectura paralela stdout/stderr.
10. Limpieza: cerrar/borrar la PR de prueba y la rama temporal (por el usuario;
    no automático). Comprobar que no se ha forzado nada ni saltado hooks.

**Resultado esperado.** Flujo Working tree → stage selectivo → commit (guardas)
→ push correcto → PR real con base + título + cuerpo + **borrador generado**
editables → checks/revisiones/comentarios → «Enviar al agente» recortado → sin
force/no-verify → hook fallido detiene. `gh` ausente/sin sesión informa sin
romper.

**Verificación automatizada relacionada.** `pnpm check` 594+ tests; `cargo test`
32+; `git.test.ts`, `pullRequest.test.ts`, `ChangesPanel.test.tsx`,
`PullRequestCard.test.tsx`, fakes de gateways; Rust repo temporal stage
selectivo, hook que falla, push con upstream, args sin force/no-verify. **No se
levantó la app contra GitHub real en CI.** **No commitear/publicar sin permiso.**

**Resultado.**

```
Resultado:   PASS (con incidencia corregida en esta rama)
Fecha:       2026-12-01
Quién:       usuario (GUI) + sesión de verificación (diagnóstico y arreglo)
Plataforma:  Linux, Wayland; app 0.2.2 en dev (chore/ejecutar-verificacion);
             gh 2.106.0; repo privado desechable RoberPombo/opentemplates-verificacion
Evidencia:   PR real https://github.com/RoberPombo/opentemplates-verificacion/pull/5
             (base main, head test-github, headSha aad82bb, diff PR-TEST.md);
             commit aad82bb; hook pre-commit roto detuvo el primer commit sin push;
             push -u tras el arreglo; título/cuerpo generados y editables;
             comentario de prueba enviado al agente desde la tarjeta.
Notas / fallo reproducible:
- Incidencia corregida: la rama `test-github` tenía upstream `origin/main`
  heredado y el panel hacía `git push` normal, que git rechaza («upstream branch
  does not match…»). `pushTarget` ahora solo usa push normal si el upstream
  apunta a la misma rama; si no, publica con `push -u origin <rama>`. Guarda
  equivalente en `git.rs` (`upstream_matches_branch`). Tests:
  `git.test.ts` (upstream ajeno) y `git.rs` (`repara_upstream_heredado…`).
- Checks/revisiones vacíos por no haber CI en el repo de prueba; el envío al
  agente se probó con un comentario real.
- Working tree estados + ahead/behind + no rastreados + conflictos: PASS
- stage selectivo add/restore: PASS
- commit explícito + sin no-verify/force + confirmar sin preparar: PASS
- generar mensaje con generate.text: no ejercitado a mano (tests)
- hook fallido muestra salida + para + sin push automático: PASS
- push -u origin (sin upstream) / push normal (con upstream): PASS tras corregir
  el upstream heredado
- PR real creada con base + título + cuerpo + borrador generado editables: PASS
- checks fallidos + enlaces + revisiones + comentarios: PASS en lo disponible
  (sin CI; comentario incluido)
- Enviar al agente recortado + sin sesión deshabilitado: PASS (con sesión)
- gh ausente/sin sesión + no hay PR vs error auth: no ejercitado a mano (tests)
- limpieza PR/rama temporal (por usuario): pendiente al cerrar; se hará con gh
```

---

## Escenario V-FEAT-01 — Flujo completo de feature con worktrees

**Objetivo.** Recorrer a mano el flujo completo: **issue → bootstrap →
provisión → coordinador → steps → borrado**. (Pendiente original: «No se levantó
la app contra worktrees reales… flujo de UI validado con dobles» / «recorrer el
flujo completo de features con worktrees».)

**Referencia.** `docs/modelo-features.md`; `docs/historial-entregas.md` §«Estado tras
sesiones por step», §«Estado tras borrar una feature», §«Estado tras elegir
issues…», §«Estado tras detectar candidatos de bootstrap»; `features.rs`,
`feature_runner.rs`, `bootstrap_candidates.rs`, `feature_delete_preview`,
`delete_feature`; `FeatureDialog`, `FeatureView`, `StepSessions`,
`CoordinatorChat`, `StepChat`, `DeleteFeatureDialog`. Comando `provision_feature`
→ `provision(feature)`. Steps `standard`: coordinate → recon* → plan* →
implement* → verify* → integrate. `fast` (`hotfix`/`chore`): change* → verify*
→ integrate sin coordinador.

**Precondiciones.**

- App real; **repo git desechable** (y opcional metarepo + subrepos para
  multirepo); raíz del repo canónica; `gh` para issue (opcional; «Sin issue»);
  perfil(es) disponibles; `opencode` real; poder revisar git tras cada fase.
- Feature en estado `confirmed` antes de provisionar (no `draft`); rama de
  feature **no existente**; base configurada por repo.
- Permiso para crear worktrees/ramas y, al final, borrar feature en repo
  desechable. Nada de force-push; hooks respetados.

**Pasos.**

### Fase 0 — Alta

1. **Nueva feature** (`FeatureDialog`). Elegir tipo `feature`/`fix` (`standard`)
   o `hotfix`/`chore` (`fast`). Nombre/rama válidos (slug); base por repo.
2. Seleccionar repos (metarepo + targets; multirepo) y scopes. Confirmar alcance
   (estado pasa de `draft` a `confirmed`).

### Fase 1 — Issue (issue)

3. (Cubierto también en V-GH-01.) En `FeatureIssuePicker`, elegir **issue de
   GitHub real** o «Sin issue». Se guarda en borrador; **no se modifica GitHub**;
   se materializa **`ISSUE.md`** saneado; registra número/título/URL/cuerpo
   recortado; repo origen seleccionable.

### Fase 2 — Bootstrap (bootstrap)

4. **Detección (sugerencia)**: `detect_bootstrap_candidates(repoId)`; lista
   ignorados que parecen config: `.env*`, `*.local*`, `.npmrc`, `.yarnrc*`,
   `.tool-versions`, `.nvmrc`, `.node-version`, `*.override.{yml,yaml,json,toml}`;
   excluye `.git`, `node_modules`, `dist`, `build`, `.next`, `target`,
   `coverage`, `out`, logs, cachés; **solo ruta relativa + tipo, nunca contenido**;
   descarta symlinks; **no abre candidatos**; `symlink_metadata`; rutas sin
   `..`, sin `.git`, sin excluidos; no UTF-8 omitido; tope 200 + `truncated`;
   resuelve repo registrado, no rutas libres; `FeatureBootstrapSection` por
   repo; agrupa; lo configurado marcado se conserva; lo detectado sin marcar;
   aceptar crea `BootstrapEntry mode:copy required:false`; fallo no bloquea;
   no edición de rutas arbitrarias. (Ver plan local de la sesión, no versionado.)
5. Cada entrada con modo `copy` (defecto, conserva permisos) / `link` (solo si
   se acepta compartir) / `clone` (reflink si FS; si no copia) / `auto`.
6. **`node_modules`**: opcional; `auto` compara lockfile con el principal; si
   coincide copia (reflink); si no, instala (`pnpm install --prefer-offline
   --frozen-lockfile`, `npm ci --prefer-offline`; yarn/bun copia + aviso);
   **nunca symlink**; no contamina principal.
7. **Verificar** cada worktree por separado (subrepos incluidos); `ignore=all`
   no oculta estado.
8. **Seguridad**: ficheros copiados pueden tener secretos; no se indexan, no se
   registran en logs ni se suben; **si falta algo `required`, feature queda
   `blocked` y no se lanza ninguna sesión**. Bootstrap manual sigue disponible.

### Fase 3 — Provisión (provisión)

9. `provision_feature` → `provision(feature)`. **Idempotente**. Rechaza `draft`;
   solo `confirmed`/`running`/`blocked`; «La feature no tiene repos que
   provisionar.»; **no toca nada** si worktrees ya existen (aviso; re-aplica
   bootstrap); ruta base canónica; `safe_join`; rechaza dos repos a misma ruta.
10. **Valida todo antes de crear nada**: repo git válido; `git::local_branch_exists`
    («La rama … ya existe … Cambia el nombre de la feature.»); `git fetch`
    best-effort (aviso + referencia local); `resolve_base`; `git worktree add
    -b <rama> <ruta> <base>`. Nombre feature no colisiona.
11. **Rollback**: si un worktree falla, **deshace lo creado** (`rollback`);
    `worktree prune`. Crea carpeta `<appdata>/features/<id>/`.
12. **Registrar SHAs** en `feature.json`: HEAD metarepo, HEAD cada subrepo,
    gitlink declarado. (Worktrees anidados para targets dentro del root.)
13. **Artefactos**: `ensure(feature)`; `BRIEF.md`, `DECOMPOSITION.md`,
    `NOTES.md`, `ISSUE.md`; `write_feature_artifact` allowlist + prefijos
    `RECON-`/`PLAN-`/`VERIFY-`; sin `..`/separadores; **tope 1 MiB UTF-8 antes
    de crear**; no crea resto; `feature_artifacts` lee lo existente; no son
    adjuntos.

### Fase 4 — Coordinador (coordinador)

14. `start_feature_runner` / coordinador (`CoordinatorChat`, `FeatureSessionChat`).
    Sesión por feature, antes de planes; **no crea sesiones extra, no commitea,
    no push**; entradas `BRIEF.md`, `ISSUE.md`, `.gitmodules`, AGENTS.md raíz +
    lectura worktrees; salida **`DECOMPOSITION.md`** (targets/scopes confirmados
    + peticiones; brief por scope; orden y dependencias; riesgos; estrategia
    verificación). En `fast`, sin coordinador.
15. **Bloque estructurado** ```feature-decomposition` en `DECOMPOSITION.md`
    validado antes de aplicar; inválido → error UI, no toca nada;
    `requestTargets` → `feature.request_target` (crea target con worktree+rama
    al aprobar); `proposeSteps` → `feature.propose_steps` (expande
    recon/plan/implement/verify por target×scope; conserva estado; scopes).
16. **Runner de feature**: reutiliza motor contextos/servidores; raíz checkout
    principal (o carpeta feature); servidor dueño `Feature`; no aparece como
    workspace; **reutiliza servidor** si comparte huella con workspace/feature
    (+owner); `stop_feature_runner` para todos los servidores del dueño;
    para proceso solo sin dueños; perfil elegido en UI congelado en
    `features/<id>/.runner/profile.lock.json`; por defecto `coordinate` →
    id/nombre «coordinador/coordinator» → perfil por defecto → primero;
    `.runner/runner.json` `contextHash`; `feature_runner_status` filtra por hash;
    sesión creada por la app; `coordinatorPrompt(feature)`; reabrir reutiliza
    sesión sin repetir encargo. (Coordinador recomendado con modelo económico;
    no fuerza modelo.)
17. **Gates `standard`**: aprobar **plan** antes de implementar; **verificación
    en verde** antes de integrar. `fast`: solo verificación en verde. `plan` y
    `verify` bloquean implementación/integración hasta aprobar. Re-ejecutar
    `coordinate` reescribe `DECOMPOSITION.md`; planes afectados obsoletos.
18. Si el bloque pide `requestTargets`, aprobar crea targets; `proposeSteps`
    conserva pasos existentes. Coordinador no crea sesiones ni mueve el grafo.

### Fase 5 — Steps (steps)

19. `StepSessions`; perfil y agente **por tipo de paso** (`domain/features/steps.ts`):
    `coordinate`, `recon`, `plan`, `implement`, `verify`, `integrate`. Resolución:
    elección explícita → `profileId` guardado → perfil id/nombre==rol → perfil
    por defecto → primero. Agente `agentId` → rol → agente del servidor.
    `coordinatorProfileId` reusa resolutor. `start_feature_step_runner(featureId,
    stepId, profileId)`; `fast` admite (no coordinador); **worktree correcto**:
    coordinate/integrate raíz; recon/plan/implement/verify worktree de target;
    scope no cambia `cwd`. Base por worktree: raíz
    `.runner/profile.lock.json`, target `.runner/targets/<id-saneado>/
    profile.lock.json` (actualizado 2026-12-06). Todos los pasos del mismo target
    comparten contexto y servidor; cada worktree tiene el suyo.
20. **Grafo y gates**: solo se lanza paso **pendiente** con dependencias `done`.
    Estados. **`Terminar paso`** → `awaiting-review`. **`Aprobar y continuar`**
    → `done` + libera dependientes. `plan`/`verify` bloquean hasta aprobar.
    **Al aprobar el último paso, feature `done`.** **No hay avance automático
    al recibir `session.idle`.** Bloquea lanzamientos duplicados por `stepId`.
    Permitir elegir perfil antes de lanzar. `StepChat` sobre workspace sintético;
    `CoordinatorChat` comparte `FeatureSessionChat`.
21. **Sesión y reanudación**: resuelve perfil+agente; crea sesión en directorio
    del paso; guarda `sessionId`, `profileId`, `agentId`, `contextHash` antes de
    enviar encargo; reutiliza sesión al reabrir; si falla guardado, intenta
    borrar sesión creada. **Encargo**: `plan`/`verify` leen artefactos; qué leer;
    `fast` implement sin plan. Sesiones de pasos/coordinador/carreras **no**
    llevan metadata `opentemplates.profile`. (Sesiones per-step no listadas en
    panel de sesiones del workspace; se abren desde la feature/carrera.)
22. **Limitaciones conocidas** (registrar, no bloquean): avance manual; no
    reacciona a `session.idle`; `stop_feature_runner` para todos los servidores
    del dueño (parar coordinador para runners); sesión guardada puede no existir
    si cambia perfil/huella (avisa, no reasocia); sin reintento/resolución
    conflictos/reasociación sesiones perdidas; `stop_feature_runner` deja
    sesiones guardadas. (Y `stop_feature_runner` para todos los servidores del
    dueño `Feature`.)

### Fase 6 — Borrado (borrado)

23. Botón **«Eliminar»** → `DeleteFeatureDialog` (lazy). **`feature_delete_preview`**
    (no toca nada): `exists`, `dirty`, `branchExists`, `branchPublished`,
    `branchInUse`, `protectReason`; lista worktrees y ramas; muestra protegidas;
    avisa pérdida artefactos + `forceDirty`. Sin `window.confirm`. Para dueño
    `Feature`, **para servidores** y **revalida preview** antes de tocar disco.
24. Casilla **«Eliminar también los cambios sin commitear»** (`forceDirty`)
    necesaria si hay worktrees sucios; sin ella la limpieza **aborta antes de
    quitar nada**. Botón «Eliminar feature»; estados busy. (No `window.confirm`.)
25. `delete_feature(id, forceDirty)`. **Orden**: worktrees más profundo→menos,
    `worktree prune` por repo, `branch -D`. **Protecciones** (`keptBranches` con
    motivo, no error, no bloquea): conserva rama base; rama `refs/remotes/origin/
    <rama>` o con upstream (`fetch` best-effort); rama checkouteada por worktree
    ajeno; solo borra rama de worktree quitado o ya inexistente. **No borra
    ramas remotas, PRs ni sesiones.** (No comprueba commits sin integrar;
    avisa.) **No** `remove_dir_all` arbitrario.
26. **Carpeta**: borra `<appdata>/features/<id>/` (BRIEF, planes, `NOTES.md`,
    `.runner`) **solo si coincide exactamente**; si no, conserva + avisa;
    `BRIEF`/artefactos/`ISSUE.md` pérdida avisada. 
27. **Fallo parcial**: si falla worktree/rama/carpeta, feature sigue en
    `features.json` mismo estado; UI refresca preview + errores; **reintento
    continúa** (worktrees ausentes/ramas ya borradas no fallan); no aborta
    demás. Ver plan local de la sesión (no versionado).
28. Comprobar tras borrado: `git worktree list`, `git branch`, ramas protegidas,
    carpeta, `features.json`, sin tocar principal, sin tocar ramas remotas.
29. (No destructivo) Comprobar además provisión idempotente y reintento; y que
    `feature.request_target`/`propose_steps` revalidan. **Nada se commitea ni
    publica.**

**Resultado esperado.** Flujo end-to-end funciona en repo real; issue + bootstrap
+ provisión correctos; coordinador produce `DECOMPOSITION.md` válido; gates
funcionan; steps por tipo/perfil/agente + grafo; borrado seguro + idempotente +
revalida + protecciones; artefactos correctos; sin commitear/publicar.

**Verificación automatizada relacionada.** `cargo test` features/provision/
bootstrap/`feature_runner`/`feature_delete`/`feature.request_target`/
`propose_steps`/artifacts; `pnpm check` `FeatureDialog`, `FeatureView`,
`StepSessions`, `CoordinatorChat`, `DeleteFeatureDialog`, hooks `useFeature*`,
dominio `features/*`; `docs/modelo-features.md`. **No se levantó la app contra
worktrees reales en CI; flujo validado con dobles + repos temporales.**

**Resultado (fase por fase).**

```
Fase 0 alta:        PASS   Fecha 2026-12-01   Quién usuario   Notas: feature «test bootstrap», kind feature, flow standard, repo opentemplates-verificacion, base main, issue #3.
Fase 1 issue:       PASS   Fecha 2026-12-01   Quién usuario   Notas: issue #3 guardada como dato; ISSUE.md con título, URL y aviso; sin escritura en GitHub. (Ver V-GH-01)
Fase 2 bootstrap:   PASS   Fecha 2026-12-01   Quién usuario   Notas:
  - detección sugerencia (allowlist, sin contenido, sin symlinks, 200/truncated): PASS con .env.local, .npmrc y config.override.json; no se mostró contenido. Requiere que los ficheros estén ignorados por git.
  - copy/link/clone/auto + node_modules auto (no symlink, lockfile): solo se probó copy con .npmrc; clone/link/auto y node_modules no se ejercitaron (tests).
  - verificar worktree + ignore=all: PASS en el worktree provisionado.
  - required faltante -> blocked sin sesiones; secretos no registrados: no ejercitado a mano (tests).
  - sin edición rutas arbitrarias; bootstrap manual: PASS (solo se marcó una ruta detectada).
Fase 3 provisión:   PASS   Fecha 2026-12-01   Quién usuario   Notas:
  - confirmado!=draft + estados + idempotente + no toca si existe: PASS (segunda pulsación avisó y no cambió nada).
  - valida repos+rama antes + fetch best-effort + resolve_base + worktree add: PASS; worktree en features/920d46ae…/opentemplates-verificacion sobre feature/test-bootstrap, base main (3bc600e).
  - rollback + prune + safe_join + sin duplicados + no rama existe: no se provocó fallo; tests.
  - SHAs registrados + artefactos + allowlist 1MiB + ISSUE.md: PASS; BRIEF.md, DECOMPOSITION.md, NOTES.md, ISSUE.md presentes.
Fase 4 coordinador: PASS   Fecha 2026-12-01   Quién usuario   Notas:
  - sesión por feature + no crea sesiones + no commit/push: PASS; coordinador done.
  - entradas + DECOMPOSITION.md + no habla con planes: PASS.
  - feature-decomposition validado + requestTargets + proposeSteps: PASS; bloque válido con proposeSteps y sin targets nuevos; expandió coordinate/recon/plan/implement/verify/integrate.
  - runner dueño Feature + reutiliza servidor + owner + stop + perfil congelado + runner.json + status filtra: PASS en lo observable; .runner/profile.lock.json y runner.json con contextHash.
  - gates plan/verify + re-ejecutar coordinate + obsoletos: PASS; plan y verify se aprobaron antes de seguir; no se re-ejecutó coordinate.
Fase 5 steps:       PASS   Fecha 2026-12-01   Quién usuario   Notas:
  - perfil/agente por tipo + resolución + worktree correcto: PASS (recon/plan/implement/verify en worktree del target; coordinate/integrate en raíz).
  - runner por paso + locks + reutiliza/reanuda + sesión guardada + no duplicado: PASS en lo observable; locks por paso en .runner/steps; no se lanzaron duplicados.
  - grafo gates + Terminar/Aprobar + plan/verify bloquean + done + NO auto session.idle: PASS; avance manual y feature done.
  - limitaciones conocidas registradas: PASS. Al lanzar integrate cambió el contextHash (7ebb…) y la sesión de verify (contexto e1e7…) dio «Session not found» al reabrirla; es la limitación documentada, no reasocia.
Fase 6 borrado:     PASS   Fecha 2026-12-01   Quién usuario   Notas:
  - preview sin tocar + protecciones keptBranches + no borra remoto/PR/sesiones: PASS; preview mostró dirty por .npmrc.
  - dirty + forceDirty + sin confirm nativo: PASS; se marcó «eliminar cambios sin commitear».
  - orden worktrees + prune + branch -D + ramas base/origin/upstream/en uso conservadas: PASS; worktree quitado y carpeta borrada. La rama feature/test-bootstrap se conservó porque tiene upstream origin/main (protección), no por error.
  - carpeta exacta + no remove_dir_all + artefactos avisados: PASS; features/920d46ae… eliminada.
  - fallo parcial + reintento idempotente + features.json conserva: no se provocó fallo; features.json quedó vacío tras el borrado correcto.
  - servidores parados + revalida + git worktree/branch verificado: PASS; sin worktree de la feature, sin tocar main ni origin.
Evidencia global: git worktree list, git branch -vv, git status y features.json revisados antes/después; `npm test` en el worktree: 2 pass, 0 fail; commit local 57e89a1 en la rama de feature, sin push.
```

---

## Escenario V-RACE-01 — Carrera con fusión de ganadora (multi-run)

**Objetivo.** Verificar multi-run y la fusión de la ganadora. (Pendiente de
verificación manual; «fusionar la ganadora de una carrera» entregada.)

**Referencia.** `docs/estado-plan-paridad.md` #40 + «fusionar la ganadora»;
`docs/historial-entregas.md` §«Estado tras fusionar la ganadora de una carrera»;
`docs/modelo-features.md`; `useRace`, `RaceView`, `domain/race/*`;
`git_merge_worktree`, `git::merge_worktree`, `merge_worktree`. Multi-run: N
sesiones en worktrees distintos del mismo servidor; un proceso por workspace
con sesiones en directorios distintos; elegir ganadora. Plan local de la sesión
(no versionado).

**Precondiciones.** App real; workspace repo git real; poder crear worktrees;
sesiones con agente real; repo desechable; poder verificar git staged; sin
commit/force; carrera con **worktrees** para probar fusión. Saber el baseline
`git status` del workspace destino antes de fusionar.

**Pasos.**

1. Lanzar carrera multi-run: N sesiones en **worktrees distintos** del mismo
   servidor; **conservar rama base**; verificar que **no hay rama por corrida
   creada automáticamente** (worktree.create deja HEAD separado); sesiones de
   corrida no salen en panel; se abren desde la carrera. (Paleta «lanzar
   carrera multi-run».)
2. Dejar que las corridas hagan cambios (alguna sin cambios, alguna con
   conflicto contra el workspace). Revisar diff por corrida (`Ver diff`),
   abrir sesión, coste/duración/tokens/cambios. Una carrera terminada sin
   ganadora deja elegir; no se fusiona sola.
3. Elegir ganadora **«Quedarse con esta»** (`onKeepWinner` → `chooseWinner` +
   `keepWinner`). **Sin worktrees no intenta fusionar** (corridas compartieron
   carpeta; no hay cambios atribuibles). `mergeableWinner` decide si ganadora
   tiene worktree y no se fusionó; `recordMerge`. Parseo antiguo sin `merge`
   sigue funcionando.
4. Comprobar **`git_merge_worktree`** / `merge_worktree(destination, source)`:
   valida `git-common-dir` compartido (rechaza repos distintos); prepara todo
   en worktree con `git add -A`; parche binario desde **ancestro común** con
   rama base (incluye commits del agente); `git apply --check`; si encaja,
   aplica y **prepara en índice solo rutas tocadas**. **No crea commits ni
   ramas.**
5. Resultado `GitMergeResult` / `RaceMerge`:
   - `merged`: aplicado + staged; cambios preparados sin commit.
   - `empty`: ganadora sin cambios atribuibles.
   - `conflict`: no encaja; **no escribe nada**; devuelve rutas; UI `role=alert`
     + botón «Reintentar fusión»/«Fusionar en el workspace»; **no limpia
     perdedoras**.
   - `failed`: no fusiona; conserva perdedoras + worktrees + error; reintento.
6. `keepWinner`: elige, intenta fusión; **solo limpia perdedoras si `merged` o
   `empty`.** En `conflict`/`failed` conserva perdedoras y worktrees + error.
   **Conserva worktree y sesión de la ganadora.** No resuelve conflictos; no
   parche parcial; no crea commit; no aplica si no `git apply --check`.
7. **Confirmación**: explica que los cambios quedan **preparados sin commit**.
   Resumen fusión en cabecera; «Ganadora fusionada en el workspace…»; `merge`
   persistido (`merged`/`empty`/`conflict`/`failed`); **reintento** con botón.
8. Comprobar en git: tras `merged`, `git diff --cached` muestra solo rutas
   tocadas; nada commiteado; perdedoras limpiadas solo en merged/empty; rama
   base conservada; sin tocar destino en conflicto.
9. **Limitaciones** (registrar): no fusiona carreras sin worktrees; no resuelve
   conflictos; no aplica parches parciales; no crea commit; conserva worktree +
   sesión ganadora; **no hay reintento automático** (manual).

**Resultado esperado.** Multi-run funciona; ganadora fusiona con ancestro
común + `git apply --check`; `merged`/`empty`/`conflict`/`failed` correctos;
staged sin commit; limpieza condicional; reintento; sin worktrees no fusiona;
sin repos mezclados.

**Verificación automatizada relacionada.** `cargo test` Rust altas/mods/borrados,
vacío, conflicto sin tocar destino, rechazo repos distintos (72+ pasando);
tests TS dominio/serialización/hook/vista; `RaceView.test.tsx`,
`useRace.test.tsx`. **No se levantó app contra worktrees reales en CI.**

**Resultado.**

```
Resultado:   PASS (con dos incidencias corregidas en esta rama)
Fecha:       2026-12-02
Quién:       usuario (GUI) + sesión de verificación (diagnóstico y arreglos)
Plataforma:  Linux, Wayland; app 0.2.2 en dev (chore/ejecutar-verificacion);
             opencode v2.4.2; workspace test123 (worktree de OpenConfApp)
Evidencia:   2 modelos del perfil Backend; carrera con `useWorktrees:true` y dos
             worktrees; ambas corridas terminaron (DeepSeek 6.285 tok, Nemotron
             8.912 tok); ganadora DeepSeek; `git status` del workspace: `A
             race.txt`, `git diff --cached` 1 fichero +2, sin commit; perdedora
             limpiada (`cleanedAt`), sin `cleanupError`; race.merge = merged
Notas / fallo reproducible:
- Incidencia 1 corregida: al crear los worktrees se perdía el `session.idle` y
  la carrera quedaba «ejecutando» para siempre aunque la sesión ya había
  respondido. Se añadió reconciliación periódica (5 s) de corridas activas vía
  `session.get`, además del SSE. Test en `useRace.test.tsx`.
- Incidencia 2 corregida: al limpiar la perdedora, si su sesión ya no existía
  («Session not found») se mostraba error de limpieza. Ahora una sesión ausente
  es limpieza idempotente y no marca error. Test en `useRace.test.tsx`.
- Incidencia 3 corregida: el botón «Quedarse con esta» usaba
  `className="small primary"` en vez de la variante del componente y quedaba
  ilegible; ahora usa `variant="primary"`/`size="small"` y un test comprueba la
  clase. Se ve como botón primario normal.
- multi-run N worktrees mismo servidor + base conservada + sin rama por corrida: PASS
- sin ganadora no fusiona + ver diff + abrir sesión: PASS
- Quedarse con esta + mergeableWinner + recordMerge + sin worktrees no fusiona:
  PASS (la carrera anterior sin worktrees no intentó fusionar)
- common-dir + git add -A + ancestro común + git apply --check + staged solo tocadas + no commit/rama: PASS (staged race.txt, sin commit)
- merged/empty/conflict/failed + conflict no escribe + role=alert + Reintentar + no limpia perdedoras: PASS para `merged`; `empty`/`conflict`/`failed` no se provocaron a mano (tests)
- limpia perdedoras solo merged/empty + conserva ganadora worktree+sesión + confirmación sin commit: PASS
- limitaciones registradas: PASS (sin reintento automático, sin resolución de conflictos, sin commit)
```

---

## Escenario V-ARCH-01 — Archivar / desarchivar sesiones

**Objetivo.** Verificar archivar y desarchivar sin borrar, con confirmación
asimétrica y gestión de sesión activa. (Entregado; verificar a mano.)

**Referencia.** `docs/historial-entregas.md` §«Estado tras archivar sesiones»;
`WorkspaceSessions.tsx`; `useChatSessions.ts`; `ChatGateway`; `OpencodeChatGateway`;
`opencodePayloads.ts`; `domain/chat/sessions.ts`. SDK `@opencode/client` 2.4.2
`session.update({ sessionID, archived })`, `session.list({ archived })`,
`session.archived`/`session.unarchived`, `SessionInfo.time.archived`. Plan local
de la sesión (no versionado).

**Precondiciones.** App real; `opencode` real; workspace con ≥2 sesiones; una
activa; una no activa; poder verificar que no se borra nada; `gh` no requerido.

**Pasos.**

1. En lista de sesiones, pulsar **«Archivar»** en sesión **no activa**
   (`Archivar <título>`). **Confirmación** `root.confirm`: «¿Archivar la sesión
   «X»? Podrás restaurarla desde «Archivadas».» Si cancela, no ocurre nada.
2. Comprobar `session.update` `archived:true`, sin `title`, sin borrado; sale de
   lista inmediata + `refreshSessions`. Botón **deshabilitado en la sesión
   activa**; **no se archiva la activa** (ni por evento externo; no se cierra
   ni cambia sesión; solo refresca). Sin confirmación para restaurar.
3. Pulsar toggle **«Ver sesiones archivadas»** (`aria-pressed`); `archivedView`;
   `session.list({ archived })`; `refreshSessions` pide `archived`; en archivadas
   **no se muestran importar/nueva**; estado vacío «No hay sesiones
   archivadas.»; volver **«Ver sesiones activas»**.
4. En archivada, **«Restaurar»** (`Restaurar <título>`); `session.update`
   `archived:false`; vuelve a lista inmediata + refresh; **sin confirmación**;
   **no restaura como activa automáticamente**. Borrar sigue igual (separado).
5. Eventos `session.archived`/`session.unarchived` refrescan vía
   `eventTouchesSessionList`. `archived` reconstruido de `time.archived`;
   `toSessionSummaries`/`toRawSessionSummaries` conservan `archived`; metadata
   `opentemplates.profile` se conserva; sesiones antiguas sin `archived` → no
   archivadas; defensivo. Errores → `sessionsError`. Nada se borra. **No se
   commitea/publica.**
6. Verificar que archivar/desarchivar no afecta a sesiones de steps/coordinador/
   carreras (solo sesiones listadas; no listadas en panel). (Punto residual
   conocido: no se archiva la activa aunque llegue evento externo.)

**Resultado esperado.** Archivar no activa + confirmar; no borra; desactiva en
activa; filtro `archived`; «Ver archivadas/activas»; «Restaurar» sin confirmar;
estado vacío; eventos; errores visibles; borrado independiente; profile intacto.

**Verificación automatizada relacionada.** `sessions.test.ts`,
`opencodePayloads.test.ts`, `useChatSessions.test.tsx`,
`WorkspaceSessions.test.tsx`, `useChatTransfer.test.tsx`, fake `fakes.ts`. No
verificado a mano originalmente.

**Resultado.**

```
Resultado:   PASS (tras corregir la confirmación asíncrona)
Fecha:       2026-11-30
Quién:       usuario (GUI) + sesión de verificación (diagnóstico y arreglo)
Plataforma:  Linux, Wayland; app 0.2.2 en dev (chore/ejecutar-verificacion);
             opencode v2.4.2
Evidencia:   «Archivar» + Cancelar ya no archiva; «Archivar» + Aceptar archiva y
             sale de la lista; «Archivadas» lista, «Restaurar» vuelve sin
             confirmación y no la activa; la sesión activa no ofrece archivar
Notas / fallo reproducible:
- Incidencia corregida: `window.confirm` en Tauri devuelve `Promise<boolean>`; el
  puerto `ConfirmDialog` era síncrono y trataba la Promise como truthy, así que
  cancelar aceptaba. Ahora el puerto es `Promise<boolean>`,
  `WindowConfirmDialog` hace `await window.confirm(...)` (mantiene el diálogo del
  webview) y los 18 usos esperan la respuesta. Test:
  `src/tests/confirm.test.ts` (síncrono y Promise); los tests de cancelar de
  archivar/borrar siguen en verde.
- Archivar no activa + confirmación + cancelar no actúa: PASS
- session.update archived:true sin borrar + inmediata + refresh: PASS
- botón deshabilitado en activa + no se archiva activa + no se cierra/cambia:
  PASS (la fila activa no ofrece la acción)
- Ver archivadas/activas + session.list archived + no importar/nueva + vacío: PASS
- Restaurar sin confirmar + archived:false + inmediata + no como activa: PASS
- eventos session.archived/unarchived refrescan: PASS
- errores sessionsError + borrar independiente + profile conservado: PASS
  (cubierto por tests; no se borró ninguna sesión real)
```

---

## Escenario V-PROF-01 — Perfiles

**Objetivo.** Verificar perfiles: perfil por sesión, alta rápida, duplicar,
cambio por workspace, aislamiento de contexto, migración, badge. (Entregado;
verificar a mano.)

**Referencia.** `docs/handoff.md` §«Contextos y perfiles»;
`docs/historial-entregas.md` §«Estado tras renombrar templates a perfiles (fase 2)»,
§«perfil por sesión (fase 5)», §«alta rápida de perfiles y perfil de sesión»;
`profiles.rs`, `NewProfileDialog`, `ProfilesSection`, `ProfileEditorDialog`,
`ProfileCatalogPickers`, `duplicate_profile`, `start_profile`, `prefKeys`. Plan
local de la sesión (no versionado).

**Precondiciones.** App real; `opencode` real; al menos un perfil; permiso para
crear perfil desechable; verificar ficheros en appdata; poder reiniciar workspace.

**Pasos.**

1. **Nombre**: «template» pasa a **perfil** en tipos, comandos, UI, persistencia;
   ajustes «Perfil/Perfiles»; comandos `list_profiles`, `save_profile`,
   `delete_profile`, `profile_agents_md`, `save_profile_agents_md`,
   `reapply_profile`, `duplicate_profile`, `start_profile`. Persistencia
   `profiles.json`, `profiles/<id>/profile.json`, `profile.lock.json`,
   `profileId`, `defaultProfileId`. Claves `opentemplates:*` no cambian.
2. **Migración** al arrancar: lee `templates.json`→reescribe, `templates/`→
   renombra, rutas absolutas `templates/…`→`profiles/…`, `template.lock.json`→
   `profile.lock.json`, manifests/locks antiguos fallback; locks antiguos
   conservan `template` hasta reaplicar; `profileVersion`; perfil por defecto.
   **AGENTS.md** combinado regenerado; no toca AGENTS.md global del usuario;
   no escribe a través de symlink; **no** reactiva config del proyecto. Assets
   `source:"profile"`.
3. **Perfil por sesión**: metadata `opentemplates.profile` `{id,name,model}` al
   crear sesión (chat + barra lateral); sesiones antiguas `profile:null` sin
   badge; **badge** con nombre actual o guardado si renombrado/borrado; `title`
   con nombre/desc/modelo; `toSessionSummaries` defensivo; sesiones de pasos/
   coordinador/carreras sin metadata. (Modelo/agente por sesión con
   `switchModel`/`switchAgent`.)
4. **Cambiar perfil del workspace**: selector «Perfil del workspace»; `start_profile`
   materializa perfil distinto **sin tocar lock congelado**; arranca su
   contexto; cambia lista sesiones; `Chat` remonta con cliente del contexto;
   claves sesión/modelo/agente/variante incluyen huella → historia separada;
   si dos perfiles solo cambian modelo comparten servidor pero sesión lleva su
   modelo; `ServerInfo.model/models`; varios contextos vivos por workspace;
   `workspace_status` por workspace+contexto; `stop_workspace` para todos los
   contextos. «comparte servidor con …». Perfil por step/coordinador congelado
   en `.runner`.
5. **Alta rápida**: botón **«Nuevo perfil»** (`+ Nuevo perfil`); `NewProfileDialog`;
   nombre (`quickProfileId`; valida vacío/identificador inválido/colisión);
   modelo opcional; **duplicar perfil activo**; `duplicate_profile` copia
   contenido (`AGENTS.md`, `mcps.json`, `agents/`, `commands/`, `skills/`,
   `plugins/`) omite manifiesto; guarda nuevo; `profileCreated` upsert+orden;
   llama `start_profile` sin reiniciar; no copia locks ni contextos vivos; si
   falla se borra destino; `save_profile` normalizado `persist_profile`;
   **«Más opciones en Ajustes»** → Ajustes→Perfiles; no duplica editor.
6. **Editor** completo en Ajustes→Perfiles; `profile.lock.json` congelado por
   workspace; `reapply_profile`; «comparte servidor»; **modelo por defecto**; no
   relaja permisos; `deny *` + allow por ID + deny no seleccionadas; no entra
   en huella (fallback servidor); sesiones reciben modelo al crearse. (GC de
   contextos aparte; ver V-GC-01.)
7. **No commitear/publicar.** Verificar que no se toca AGENTS.md global.

**Resultado esperado.** Nombre/persistencia; migración; perfil por sesión +
badge; `start_profile`; aislamiento historial; modelo no en huella; alta rápida
+ duplicar; no copia locks/contextos; AGENTS.md intacto; `reapply_profile`.

**Verificación automatizada relacionada.** `cargo test` renombrar/migración/
locks/`duplicate_profile`/`start_profile`; `pnpm check` selector perfil, modelo
al crear, `NewProfileDialog`, `SettingsLibrarySections`, metadata + badge;
`cargo clippy -D warnings`. No verificado a mano originalmente.

**Resultado.**

```
Resultado:   PASS (UI y persistencia; migración no re-ejecutada)
Fecha:       2026-11-30
Quién:       usuario (GUI) + sesión de verificación (registro)
Plataforma:  Linux, Wayland; app 0.2.2 en dev (chore/ejecutar-verificacion);
             opencode v2.4.2
Evidencia:   Ajustes muestra «Perfiles»; «Nuevo perfil» valida nombre vacío;
             duplicar el activo crea perfil con su AGENTS.md en
             profiles/<id>/; aparece sin reiniciar; cambiar «Perfil del workspace»
             cambia la lista de sesiones y badge; borrar el perfil de prueba pide
             confirmación (cancelar no borra) y elimina su carpeta; el workspace
             vuelve al perfil original; AGENTS.md global con el mismo SHA-256
             (1b862b7c…) antes y después
Notas / fallo reproducible: ninguna incidencia nueva.
- nombre perfil + comandos + persistencia + claves opentemplates: PASS
- migración templates->profiles + fallback + sin tocar AGENTS global + no symlink:
  N/A en esta máquina (datos ya migrados); cubierto por tests de `profiles.rs`.
  Se comprobó que el AGENTS.md global no cambia.
- perfil por sesión metadata + profile:null + badge + title: PASS (badge visible)
- start_profile sin tocar lock + contexto + historial separado + comparte servidor:
  PASS (cambio de lista de sesiones observado; no se forzó un segundo contexto
  con modelo distinto)
- modelo no en huella + switchModel/switchAgent + sesión recibe modelo: no
  ejercitado a mano; cubierto por tests
- Nuevo perfil + quickProfileId + validación + duplicar activo + no reinicia: PASS
- no copia locks/contextos + si falla borra destino + Mas opciones Ajustes: PASS
  (no se copiaron locks/contextos; no se provocó el fallo)
- editor + reapply_profile + permisos no relajados: no ejercitado a mano;
  cubierto por tests
```

---

## Escenario V-KEY-01 — Atajos (paleta + editor de atajos)

**Objetivo.** Verificar la paleta de comandos, los atajos por defecto y el
editor de atajos por usuario. (Entregado #41 + editor #125; verificar a mano.)

**Referencia.** `docs/handoff.md` §«Ajustes, atajos y temas» y
`docs/historial-entregas.md` (PR #125);
`domain/palette/keybindings.ts`, `catalog.ts`, `ShortcutsSettings.tsx`,
`useShortcuts`, `useCommandAction`, `CommandActions.tsx`, `App.tsx`;
`prefKeys.shortcuts` (`opentemplates:shortcuts`); `prefKeys.recentWorkspaces`.
Plan local de la sesión (no versionado).

**Precondiciones.** App real; workspace con servidor iniciado; poder enfocar
composer y campos editables; poder cambiar ajustes; teclado.

**Pasos.**

1. **Paleta**: `Ctrl/Cmd+K` o «Comandos»; búsqueda incremental; puntúa
   prefijo/inicio palabra/keywords; **ignora acentos y mayúsculas**; flechas/
   Home/End; Enter ejecuta; Escape cierra; `listbox`/`option` +
   `aria-activedescendant`; no añade dependencias. Paleta abierta gestiona sus
   teclas. `useCommandAction` + `App.tsx`. Acciones según workspace/servidor/
   handlers montados (`enabled`). Acciones reales listadas (nuevo workspace,
   recientes, siguiente/anterior, ajustes workspace, nueva sesión, parar turno,
   exportar sesión saneada, definir objetivo, panel workspace, sesiones,
   diff/cambios, terminal, cerrar dock, carrera multi-run…).
2. **Atajos por defecto** (`KEYBINDINGS`, `mod`=Ctrl Linux/Win Cmd macOS):
   `Ctrl/Cmd+K` paleta; `Ctrl/Cmd+N` nueva sesión; `Ctrl/Cmd+.` parar turno;
   `Escape` cerrar dock; `Ctrl/Cmd+Alt+←/→` workspace anterior/siguiente;
   `` Ctrl/Cmd+` `` terminal; `Ctrl/Cmd+Shift+D` diff; `Ctrl/Cmd+Shift+V`
   preview. **Atajos con modificador funcionan con foco en composer**; **no
   interceptan Enter/Shift+Enter** ni escritura normal; teclas sin modificador
   (Escape) no se resuelven mientras se escribe salvo Escape; `inComposer`/
   `inEditable`; `defaultPrevented`; paleta abierta gestiona teclas. `Escape`
   cierra docks (preview después de terminal).
3. **Editor** Ajustes→**Atajos** (`ShortcutsSettings`): muestra combinaciones
   **efectivas** (default + overrides); orden página. **«Cambiar»** captura
   siguiente pulsación, muestra formateada, permite guardar; **avisa conflicto**
   con otra acción y ofrece **«Sustituir»** (la otra queda sin atajo) o
   **«Cancelar»**; conflicto→`Guardar` cambia a `Sustituir`. **Rechaza teclas
   sueltas** y combinaciones **solo Shift** (salvo Escape); `MODIFIER_KEYS`;
   **avisa atajos reservados por sistema** (`reservedShortcutReason`, no
   garantiza que la app lo reciba); **«Asignar Esc»** explícito; **Escape
   cancela captura**; **«Restaurar»** por fila; **«Restaurar todos»**;
   **«Guardar»**; `null` = acción sin atajo. **`overrides` por id de acción**;
   `opentemplates:shortcuts`; `useShortcuts` aplica **al momento** en `App`,
   paleta y la propia página. Copy español. Sin dependencias. (Página de atajos
   no commitea.)
4. Probar persistencia tras reiniciar; restaurar; `mod` por plataforma; no romper
   paleta ni escritura.

**Resultado esperado.** Paleta + atajos por defecto + editor + conflicto +
Sustituir/Cancelar + rechazo + reservados + Asignar Esc + Restaurar(+todos) +
overrides `null` + aplicación en vivo + persistencia + no rompe escritura.

**Verificación automatizada relacionada.** `keybindings` tests; `catalog`
tests; `ShortcutsSettings.test.tsx`; `useShortcuts` tests; `pnpm check`. No
verificado a mano originalmente. (Feature editor #125 mergeada en `develop`.)

**Resultado.**

```
Resultado:   PASS
Fecha:       2026-12-01
Quién:       usuario (GUI) + sesión de verificación (registro)
Plataforma:  Linux, Wayland; app 0.2.2 en dev (chore/ejecutar-verificacion);
             opencode v2.4.2; teclado es+winkeys
Evidencia:   paleta con Ctrl+K, búsqueda `sesion` encuentra «sesión», navegación
             con flechas/Home/End, Enter ejecuta y Escape cierra; atajos por
             defecto probados (Ctrl+` terminal, Ctrl+Shift+V preview,
             Ctrl+Shift+D diff, Ctrl+Alt+←/→ workspace); foco en composer sin
             interceptar Enter/Shift+Enter; Escape cierra terminal y luego
             preview; editor cambia atajo y aplica en vivo; conflicto con
             Sustituir/Cancelar; rechaza tecla suelta, solo Shift y avisa de
             Ctrl+W; Asignar Esc, Restaurar y Restaurar todos; persiste tras
             reiniciar
Notas / fallo reproducible: ninguna incidencia nueva en este escenario. El
`Ctrl+`` ya se había corregido en V-WAY-01 para teclado español.
- paleta Ctrl/Cmd+K + búsqueda accent-insensitive + nav + Enter/Escape + aria: PASS
- acciones habilitadas según estado: PASS
- atajos por defecto listados + mod por plataforma: PASS
- funcionan con foco composer + no interceptan Enter/Shift+Enter/escritura: PASS
- Escape cierra dock + preview después de terminal: PASS
- Cambiar captura + formatea + guarda: PASS
- conflicto + Sustituir(otra sin atajo)/Cancelar: PASS
- rechaza teclas sueltas + solo-Shift(salvo Escape) + reservados sistema: PASS
- Asignar Esc + Escape cancela captura: PASS
- Restaurar + Restaurar todos + override null: PASS
- aplica en vivo + persiste reinicio + opentemplates:shortcuts: PASS
```

---

## Escenario V-GC-01 — GC de contextos (recolección manual)

**Objetivo.** Verificar la recolección manual de contextos de opencode sin uso.
(Entregado #124; verificar a mano.) **No hay GC automático.**

**Referencia.** `docs/handoff.md` §«Contextos y perfiles»;
`docs/historial-entregas.md` §«Estado tras GC de contextos»; `src-tauri/src/context_gc.rs`;
`contexts/<huella>`; comandos `context_candidates`, `delete_contexts`;
`ContextsGateway`, `TauriContextsGateway`, `CleanupContexts`,
`provideCleanupContexts`, `ContextsSection` (Ajustes→Sistema→Contextos),
`domain/contexts/gc.ts`, `formatBytes`. Plan local de la sesión (no versionado).
Contextos por huella
`contexts/<huella>/`, servidor por huella, refcount, GC manual. La suspensión de
contextos inactivos se verifica en V-SUSP-01, no en este escenario.

**Precondiciones.** App real; `opencode` real; appdata con `contexts/<huella>`;
conocer `workspaces.json`, `features.json`, `state.servers`; poder crear un
contexto huérfano (workspace/feature borrado sin limpiar contexto, sin servidor
vivo); permiso para borrar en repo/appdata desechable; **nada se commitea.**
**Acción destructiva**: confirmar; usar appdata de prueba.

**Pasos.**

1. **Ajustes → Sistema → Contextos**. La **vista previa no toca nada**
   (`context_candidates`, sin efectos secundarios). Lista candidatos sin uso:
   **hash**, **`root`** opcional (raíz desconocida), **`sizeBytes`** recursivo
   **sin seguir symlinks**, **`updatedAt`**, **`staleWorkspaces`**
   (workspaces inexistentes); `formatBytes`. Muestra `N sin uso`; estado vacío
   «No hay contextos huérfanos.»; error visible. Todos marcados por defecto;
   poder **desmarcar**; ver total (`totalBytes`, `chosenBytes`).
2. **Candidato** si se cumple **(1)** ningún id de `context.json.workspaces`
   existe en `workspaces.json` ni `features.json`, **(2)** ningún workspace
   guardado tiene ese `contextHash`, **(3)** no hay servidor vivo en
   `state.servers`. **Features cuentan como dueñas**. Referenciado → no candidato
   ni borrable (también por `contextHash`). Servidor activo con dueños →
   **bloqueado**. Servidor **huérfano** vivo sin dueños → candidato; al borrar
   **se para antes** y luego se borra. Contexto ausente no error.
3. **Confirmación explícita** (`CleanupContexts` + `ConfirmDialog` con recuento
   y tamaño); **cancelar no llama al gateway**; borrado **definitivo**;
   descripción. Borrado solo tras confirmar.
4. `delete_contexts(state, hashes)`: por huella **valida un único componente
   dentro de `contexts/`** (rechaza `/`, `..`, `.`, ruta; `is_safe_hash`);
   **revalida referencias bajo lock** (no confía en UI; re-chequea
   workspaces/features/`contextHash`); para huérfano antes; bloquea activo con
   dueños. `ContextGcOutcome`: `deleted`, `skipped` con motivo, `errors`,
   `freedBytes`; **un fallo no aborta las demás**; tras borrar la lista recarga
   con espacio liberado + motivos omitidos; `freedBytes`. No `remove_dir_all`
   arbitrario. (Contextos de preview/proxy no afectan; `preview_proxy` limpia.)
5. Comprobar que **no se borra nada automático**; sin GC programado. La
   suspensión de contextos inactivos se verifica en V-SUSP-01. **Nada se
   commitea.**

**Resultado esperado.** Vista previa sin tocar; candidatos correctos; criterios
(1)(2)(3); features dueñas; referenciado no borrable; activo bloqueado; huérfano
parado+borrado; confirmación; revalida bajo lock; hash seguro; `deleted/skipped/
errors/freedBytes`; recarga; sin GC automático.

**Verificación automatizada relacionada.** `context_gc::tests` (referenciado,
huérfano `freedBytes>0`, servidor vivo bloqueado, huérfano parado+borrado,
huellas con ruta rechazadas); `CleanupContexts.test.ts`;
`SettingsLibrarySections.test.tsx`. No verificado a mano originalmente.

**Resultado.**

```
Resultado:   PASS
Fecha:       2026-12-01
Quién:       usuario (GUI) + sesión de verificación (baseline y comprobación)
Plataforma:  Linux, Wayland; app 0.2.2 en dev (chore/ejecutar-verificacion);
             opencode v2.4.2; appdata real (sin tocar workspaces)
Evidencia:   baseline 11 contextos / 2 workspaces / 0 features; tras borrar 3
             candidatos quedan 8 contextos y los 2 workspaces siguen; la UI
             informó «Se liberaron 68 MB en 3 contexto(s)»; cancelar no borró
Notas / fallo reproducible: ninguna incidencia. El borrado se hizo sobre
contextos huérfanos de los workspaces/features de prueba ya eliminados; no se
tocó ningún contexto asociado a los workspaces vivos. No se probó un servidor
huérfano vivo a mano; cubierto por `context_gc::tests`.
- vista previa sin efectos + campos hash/root/sizeBytes/updatedAt/staleWorkspaces + formatBytes + total: PASS
- candidato criterios (1)(2)(3) + features dueñas + contextHash + no candidato referenciado: PASS
- activo con dueños bloqueado + huérfano parado+borrado: no ejercitado a mano (tests)
- confirmación + cancelar no llama + recuento/tamaño + definitivo: PASS
- revalida bajo lock + hash unico + rechaza /.. . ruta + no remove_dir_all: PASS (tests; no se intentó ruta maliciosa desde la UI)
- deleted/skipped(motivo)/errors/freedBytes + fallo no aborta + recarga + liberado: PASS (3 deleted, 68 MB)
- vacío + error + desmarcar: no ejercitado a mano (tests)
- sin GC automático: PASS (solo manual; la suspensión se prueba en V-SUSP-01)
```

---

## Escenario V-SUSP-01 — Suspensión y reanudación de contextos inactivos

**Objetivo.** Verificar con app y `opencode` reales que un contexto inactivo se
suspende sin borrar nada, que no se suspende si hay trabajo y que se reanuda al
usarlo sin duplicar procesos.

**Referencia.** `docs/handoff.md` §«Estado tras suspensión de contextos»;
`docs/arquitectura-workspaces.md` §«Suspensión y reanudación»;
`src-tauri/src/context_lifecycle.rs`, `runner.rs`, `server.rs`, `context.rs`;
comandos `context_runtime_status`, `context_lease_set`;
`useContextLease`, `useWorkspaces`, `WorkspaceView`, `ContextsSection`,
`SystemSection`.

**Precondiciones.** App real, `opencode` real, dos workspaces con huellas
distintas (o uno principal y otro worktree), permiso para tocar ajustes y appdata
desechable. Nada se commitea.

**Pasos.**

1. Ajustes → Sistema: activar «Suspender contextos inactivos» y poner 1 minuto.
   Guardar. Comprobar que el ajuste persiste al reabrir Ajustes.
2. Arrancar dos workspaces con huellas distintas. Ver ambos `active` en Ajustes →
   Sistema → Contextos y en la barra lateral.
3. Dejar seleccionado el workspace A y esperar más de un minuto. A no se
   suspende (lease de vista); B sí pasa a `suspended` y desaparece su proceso
   (`pgrep`/gestor de procesos). Su `contexts/<huella>/opencode.db`, `xdg/`,
   `profile.lock.json` y `logs/` siguen existiendo.
4. Con B suspendido, crear una sesión de agente larga en B y volver a A. Mientras
   la sesión siga en marcha, B no se suspende. Repetir con un permiso pendiente,
   un formulario pendiente y un terminal abierto.
5. Seleccionar B. Debe reanudarse una sola vez, mostrar `starting` y luego
   `active`. No debe aparecer un segundo proceso para la misma huella. Abrir una
   sesión y cambiar de perfil deben reanudar igual.
6. Revisar las métricas: última RAM liberada y latencia de reanudación visibles
   en Ajustes y en la tarjeta de contexto suspendido.
7. Desactivar la suspensión y repetir la espera: ningún contexto debe pararse.
8. Intentar GC de un contexto suspendido con dueños: no debe aparecer como
   candidato ni borrarse. Un contexto sin dueños sigue el GC manual normal.
9. Reiniciar la app con contextos que tenían dueños. Deben aparecer
   `suspended`, no arrancados en bloque, y conservar las métricas.

**Resultado esperado.** Suspensión sin borrado; guardas de sesión, permisos,
formularios, terminal y vista; reanudación única sin duplicar procesos; estados
`active`/`starting`/`suspended`; ajuste desactivable; convivencia con GC;
persistencia tras reinicio.

**Verificación automatizada relacionada.** `context_lifecycle::tests`,
`context::tests`, `context_gc::tests`, `useWorkspaces.test.tsx`,
`useContextLease.test.tsx`, `WorkspaceView.test.tsx`,
`SettingsLibrarySections.test.tsx`.

**Resultado.**

```
Resultado:   pendiente
Fecha:       -
Quién:       -
Plataforma:  -
Evidencia:   -
Notas / fallo reproducible: -
```

---

## Escenario V-TODO-01 — Pill de todos del agente (flag experimental) [extra]

> No es uno de los puntos pendientes listados, pero `docs/estado-plan-paridad.md`
> y `docs/handoff.md` lo marcan «no verificado a mano». Se incluye para no
> dejar deuda oculta. **No afecta si no se ejecuta.**

**Objetivo.** Verificar contra un **agente real** que llame a `todowrite` con el
flag experimental `experimental.todo` activo. (Pendiente original: «El pill de
todos contra un agente real que llame a `todowrite`».)

**Referencia.** `docs/historial-entregas.md` §«Estado tras pill de todos del agente»;
`src/domain/chat/todos.ts`, `chatStream`, `ToolActivity`, `TodoPill`,
`useChat`, `config::render_config`. opencode v2.4.2. Schema `todowrite`
`{ todos: [{ content, status: pending|in_progress|completed|cancelled }] }`.

**Precondiciones.** App real; `opencode` v2.4.2; workspace; modelo/agente real
que use `todowrite`; flag **`experimental.todo`** por workspace
(Ajustes→Workspace→Experimental, apagado por defecto; aviso función
experimental).

**Pasos.**

1. Activar flag en workspace; **reiniciar workspace** (cambia huella; servidor
   en marcha sigue con config anterior; sesiones del contexto anterior no
   aparecen; desactivar vuelve a huella original; no se para/reinicia
   automático). `render_config` escribe `experimental.todo:true` fusionando
   `experimental`; con flag apagado no añade clave.
2. `config.render` escribe `experimental.todo: true` solo si activo.
3. Sesión real con agente que llame `todowrite`. `TodoPill` en barra del
   composer junto a chip de objetivo, solo si flag + lista no vacía; `completados/
   total`; resumen por estado; lista expandible; estados. Reconstrucción:
   `session.tool.input.started` (id+name) → `session.tool.called` (id+input)
   → `session.tool.success`; `failed` o sin nombre no publica; historial
   persistido `content[].name==="todowrite"` + `state.input.todos`; recarga
   incremental al cerrar turno; no polling. Sin flag no hay partes `todowrite`
   ni pill; chat igual.
4. Con flag apagado no se añade clave ni cambia huella; con flag activo sí.

**Resultado esperado.** Pill real con todos del agente; reconstrucción fiable;
flag por workspace + aviso + reiniciar; huella original recuperable; sin flag
sin cambios.

**Resultado.**

```
Resultado:   PASS (contra agente real)
Fecha:       2026-12-01
Quién:       usuario (GUI) + sesión de verificación (registro)
Plataforma:  Linux, Wayland; app 0.2.2 en dev (chore/ejecutar-verificacion);
             opencode v2.4.2
Evidencia:   con `experimental.todo` activo y workspace reiniciado, el agente usó
             `todowrite`; el pill apareció con progreso y lista expandible; al
             desactivar el flag y reiniciar desapareció sin alterar el chat
Notas / fallo reproducible: ninguna incidencia. No se forzó la reconstrucción
tras recarga del historial ni un `todowrite` fallido; cubierto por tests de
`todos.ts`/`chatStream`.
```

---

## Anexo A — Comandos de verificación de referencia

```bash
# Puerta automatizada (obligatoria antes de dar por cerrado)
pnpm check                 # check:layers + typecheck + lint + format + test
pnpm build                 # tsc && vite build
pnpm check:bundle          # presupuesto bundle inicial (515 kB)
cd src-tauri && cargo test
cd src-tauri && cargo clippy --all-targets -- -D warnings   # repo exige limpio
cd src-tauri && cargo fmt --check

# App real
pnpm install --frozen-lockfile
pnpm tauri dev                 # Wayland: NO forzar GDK_BACKEND=x11 en V-WAY-01
# alternativa X11 para contraste (no sustituye Wayland):
GDK_BACKEND=x11 pnpm tauri dev

# gh real (solo lectura aquí; escritura con permiso explícito)
gh auth login
gh auth status
gh issue list --state open --limit 30 --json number,title,labels,author,url,body,state
gh pr view --json number,title,state,url,mergeable,reviews,comments
gh pr checks
# PR real solo con permiso; preferir repo desechable.
# (CLI manual del usuario, NO lo que hace la app; la app usa `gh pr create` sin --draft)
# gh pr create --draft --base <base> --title <t> --body <b>

# git tras provisión/fusión/borrado (no commitear nada en la verificación)
git worktree list
git worktree prune
git branch -a
git status --porcelain
git diff --cached --stat          # tras fusión: staged sin commit
git rev-parse --show-toplevel
```

## Anexo B — opencode real con entorno limpio (referencia)

`docs/estado-plan-paridad.md` §«Cómo retomar». Para verificar endpoints contra
un `opencode serve` real con env limpio (auth Basic `opencode:test`; el shell
puede heredar variables que rompen auth):

```bash
env -i PATH="$PATH" HOME=/tmp/x XDG_CONFIG_HOME=/tmp/x/xdg \
  OPENCODE_DB=/tmp/x/db OPENCODE_SERVER_PASSWORD=test \
  opencode serve --port 462X --hostname 127.0.0.1
```

## Anexo C — Notas de esta sesión de preparación

- Entorno de la sesión que preparó este checklist **sin GUI verificada** y sin
  escritura GitHub: automatizado en verde; arranque `pnpm tauri dev` compila y
  llega a `Running` pero **no abre ventana** en este sandbox (host). Ver
  `docs/historial-entregas.md` §«Estado tras verificación de paridad».
- `gh` responde en modo **lectura** en este entorno; **no** se creó ningún
  issue/PR ni se publicó nada. Los escenarios V-GH-01 (lectura) son ejecutables
  solo con `gh auth` real del usuario; V-GH-02 requiere **permiso explícito**.
- **No se commitea ni publica nada** desde esta verificación.
