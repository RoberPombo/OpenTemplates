# Handoff — estado actual de OpenTemplates

Aplicación de escritorio (Tauri v2 + React/TypeScript) para lanzar y coordinar
sesiones de [opencode](https://opencode.ai) por contexto y workspace. Un contexto
agrupa la configuración que opencode carga al arrancar (MCPs, skills, plugins e
instrucciones) y sirve a todos los workspaces que producen la misma huella; los
perfiles definen esa configuración por sesión.

Última actualización: 2026-12-02, rama `feature/suspension-contextos` sobre
`develop` (`f1c32b5`). La verificación manual anterior sigue en verde (V-WAY,
V-SEL, V-ARCH, V-PROF, V-KEY, V-TODO, V-GH-01, V-FEAT-01, V-GH-02, V-GC-01 y
V-RACE-01); V-SUSP-01 queda como escenario manual nuevo. Versión `0.2.2`.

Este documento contiene **solo lo vigente**. La cronología de entregas está en
[`historial-entregas.md`](historial-entregas.md); el cierre del plan de paridad y
lo que queda de verdad, en [`estado-plan-paridad.md`](estado-plan-paridad.md); el
índice de toda la documentación, en [`README.md`](README.md).

## Estado por áreas

### Contextos y perfiles

- La **huella de contexto** (SHA-256, versión 1) resume la raíz del proyecto, la
  configuración renderizada y el `AGENTS.md` combinado. El modelo **no** entra en
  la huella: se elige al crear cada sesión y el contexto lo usa como fallback.
- Un único `opencode serve` por huella, compartido por todos sus workspaces. Cada
  contexto vive en `<appdata>/contexts/<huella>/` con `xdg/opencode/opencode.json`,
  `xdg/opencode/AGENTS.md`, `opencode.db`, `profile.lock.json`, `context.json`
  (raíz y workspaces) y `logs/server.log`. El `auth.json` es compartido: un login
  sirve para todos los contextos.
- Los **perfiles** (antes templates) agrupan rol, agentes, skills, MCPs, comandos,
  plugins y modelo por defecto. Persisten en `profiles.json` y
  `profiles/<id>/` (`profile.json`, `AGENTS.md` y assets). La migración lee
  `templates.json`, `templates/` y `template.lock.json` como fallback y reescribe
  el formato nuevo; también migra el directorio legado `com.alukard.openconf` y
  las preferencias `openconf:`.
- El workspace congela su perfil principal (`profile.lock.json`) y se puede
  cambiar de perfil desde la cabecera: `start_profile` materializa ese perfil sin
  tocar el lock, arranca o reutiliza su contexto y cambia la lista de sesiones.
  Cada contexto guarda sus claves de sesión, modelo y agente, así que dos perfiles
  no comparten historial. La lista marca con un badge el perfil de cada sesión.
- El selector permite **alta rápida** («Nuevo perfil», con opción de duplicar el
  activo) mediante `duplicate_profile`, que copia los assets del perfil de origen.
- El **GC de contextos** es manual: Ajustes → Sistema → Contextos muestra los
  contextos sin uso (hash, raíz, tamaño y última actualización), pide confirmación
  explícita, revalida en Rust y detiene el servidor huérfano antes de borrar. No hay
  GC automático.
- La **suspensión de contextos inactivos** está entregada en
  `feature/suspension-contextos`. Un contexto con dueños y sin actividad para el
  timeout configurado (30 min por defecto, desactivable) para su proceso, pero
  conserva `context.json`, `xdg/`, `opencode.db`, `profile.lock.json` y `logs/`.
  No se suspende con sesiones activas, permisos, formularios, PTYs ni leases de
  la UI (vista, chat, terminal, preview, carrera o cambio de perfil). Al abrir
  el workspace, abrir una sesión o cambiar de perfil se reanuda una sola vez. El
  estado `active`/`starting`/`suspended`, la RAM liberada y la latencia de
  reanudación se ven en Ajustes → Sistema → Contextos y en la barra lateral.
  Persiste en `context.json` (`suspendedAt`, `lastResumeMs`, `lastFreedBytes`) y
  se hidrata al arrancar, sin arrancar todos los contextos en bloque.

### Estado tras suspensión de contextos

- El supervisor de `context_lifecycle` corre cada 30 s. Solo considera
  contextos activos con dueños; un contexto huérfano sigue siendo asunto del GC.
- Antes de suspender consulta `session.active`, permisos, formularios y PTYs del
  servidor. Si la sonda falla, no suspende.
- Los leases de la UI tienen TTL de 10 min y se renuevan cada 60 s. La vista del
  workspace seleccionado mantiene uno, así que no se suspende lo que se está
  usando.
- `workspace_status` solo devuelve servidores activos; `context_runtime_status`
  devuelve las tres fases y es lo que alimenta el estado visible.
- La parada explícita sigue desenganchando dueños y borrando el handle. Solo la
  suspensión conserva dueños para reanudar.
- Límite conocido: un cierre brusco del sistema puede dejar un `opencode serve`
  huérfano fuera de la app; no se persiguen PIDs entre arranques.

### Repos, workspaces y worktrees

- Un workspace puede ser checkout principal, worktree o carpeta ad-hoc. La raíz se
  canonicaliza con `git rev-parse --show-toplevel`; los worktrees usan una raíz
  configurable y una rama base editable (`origin/<principal>` por defecto).
- Si se intenta abrir otro workspace sobre el mismo checkout principal se avisa;
  para trabajo en paralelo se usa un worktree.
- Los issues de GitHub pueden nombrar el workspace y la rama (`<número>-<slug>`);
  sin `gh` queda el alta manual. `repair_workspace` recrea el worktree de un
  workspace `missing` desde el estado guardado.
- Borrar un **workspace** elimina su worktree y conserva la rama. Borrar una
  **feature** es otra operación: `feature_delete_preview` enseña qué se tocará
  (sucio, rama publicada o en uso, motivo de protección) y `delete_feature` borra
  worktrees y ramas tras revalidar; nunca fuerza sin confirmación.

### Features con worktrees

- El flujo de una feature parte de un issue o de un encargo manual, provisiona
  sus worktrees y lo ejecuta con un coordinador y un runner por feature.
- Las **sesiones por step** resuelven perfil y agente por tipo de paso
  (`coordinate`, `recon`, `plan`, `implement`, `verify`, `integrate`), con la
  elección explícita por delante del `profileId` guardado y del perfil cuyo id o
  nombre coincide. El usuario confirma terminar y aprobar cada step; el avance no
  es automático.
- El alta detecta **candidatos de bootstrap** ignorados por el repo (`.env*`,
  `.npmrc`, `.tool-versions`, overrides…) y puede elegir **issues de GitHub** con
  `gh issue list` en el cwd del repo.
- El **multi-run** lanza la misma petición en varias sesiones sobre worktrees del
  mismo servidor y permite comparar; `git_merge_worktree` fusiona la ganadora
  aplicando un parche desde el ancestro común, sin crear commits ni ramas, y
  devuelve `conflict` sin escribir si no encaja.

### Chat y sesiones

- Lista de sesiones por workspace con búsqueda, renombrar, archivar/desarchivar
  (sin borrar) y borrar; se recuerda la activa. El historial vive en el
  `OPENCODE_DB` del contexto.
- Chat con streaming, dock de permisos y preguntas sobre el composer, comandos
  `/` y skills invocables, notificaciones nativas (solo sin foco y con throttle) y
  export/import/fork de sesión con comandos Tauri para leer y escribir el JSON.
- **Objetivos de sesión** con `generate.decisions` (`continue`/`done`/`blocked`) y
  guardas duras de turnos y estado; no se usan heurísticas de texto.
- **Pill de todos** del agente con el flag experimental `experimental.todo` por
  workspace, apagado por defecto. Reconstruye el progreso del stream
  (`session.tool.input.started` + `session.tool.called`/`success`) y usa el
  historial persistido como respaldo.

### Inspector, git y PR

- Inspector con pestañas de consumo (`session.stats`, rangos, desglose por modelo
  y presupuesto), estado de git, diff, ficheros, MCPs y recursos.
- Flujo git sobre el panel de cambios: stage selectivo, commit asistido (mensaje
  generado del diff staged), push y tarjeta de PR con `gh`. La tarjeta permite
  editar base, título, cuerpo y borrador, ver checks, revisiones y comentarios, y
  enviar al agente un resumen recortado. Las guardas impiden `--force` y
  `--no-verify`; un hook fallido detiene la operación.
- La tarjeta de PR se validó con dobles y `gh` simulado; la PR real sigue en el
  checklist manual (V-GH-02).

### Preview

- Dock inferior por workspace con URL o puerto, selector de dispositivos, sondeo,
  «Reintentar» y envío del contexto al agente. Solo se embeben servidores locales:
  la CSP acota `frame-src` a `localhost`/`127.0.0.1` y el iframe no recibe IPC de
  Tauri.
- El **selector de elemento** (fase 1) usa un proxy propio loopback que inyecta
  script en la página; valida el `postMessage`, restaura con Escape y no cambia
  CSP ni capabilities. La fase 2 (screenshot, consola y HMR por WebSocket) no está
  autorizada.

### Ajustes, atajos y temas

- Ajustes unificados en un diálogo con navegación lateral.
- Paleta de comandos con `Ctrl/Cmd+K` y catálogo declarativo de acciones; editor
  de atajos por usuario con detección de conflictos, acciones reservadas,
  «Sustituir», «Asignar Esc» y restaurar por defecto. Se persiste en
  `opentemplates:shortcuts` y no rompe la escritura en campos de texto.
- Temas claro, oscuro y Pitch Black con tokens de tema. Notificaciones y flags
  experimentales se configuran en Ajustes; `experimental.todo` es por workspace.

### Plataforma, release y seguridad

- Tauri 2.13.0, Rust estable (1.100.1 en la auditoría), opencode v2 (probado
  con v2.4.2), Node.js 20+ y pnpm 10+. En Linux hacen falta `webkit2gtk-4.1` y, para los
  diálogos, `xdg-desktop-portal` con un backend GNOME/KDE.
- Release con `release-please` + `tauri-action` y updater al arrancar; seguimos en
  `0.x` a propósito. Detalles, secretos y cómo probar una release en
  [`releases.md`](releases.md).
- Auditoría de seguridad y dependencias de 2026-11-29:
  [`auditoria-seguridad-2026-11-29.md`](auditoria-seguridad-2026-11-29.md)
  (`cargo audit` 0 vulnerabilidades, 4 crates *unmaintained* sin fix;
  `pnpm audit` 0). El modelo de confianza, la CSP y lo que depende de una persona
  están en [`seguridad.md`](seguridad.md) y [`../SECURITY.md`](../SECURITY.md).

## Invariantes verificados (no romper)

- Un proceso `opencode serve` por **huella de contexto** (no por workspace):
  - `XDG_CONFIG_HOME=<appdata>/contexts/<huella>/xdg`
  - `OPENCODE_DB=<appdata>/contexts/<huella>/opencode.db`
  - `OPENCODE_DISABLE_PROJECT_CONFIG=1`
  - `OPENCODE_SERVER_PASSWORD` aleatoria y puerto libre.
  - Data dir compartido: `auth.json` compartido, un login para todos.
  - La huella cubre raíz del proyecto + config renderizada + `AGENTS.md`
    combinado. Dos workspaces con la misma huella comparten servidor y DB.
- CORS: pasar `http://localhost:1420`, `http://tauri.localhost`,
  `https://tauri.localhost`, `tauri://localhost`.
- CSP: el preview necesita `frame-src http://localhost:* http://127.0.0.1:*`; la
  URL es configurable en puerto y ruta, pero solo se embeben servidores locales.
  El iframe es de otro origen, no recibe IPC de Tauri y no se puede inspeccionar
  desde el webview padre.
- **Skills**: el descubrimiento NO respeta `XDG_CONFIG_HOME`; se descubren las de
  `~/.config/opencode/skills`, `~/.claude/skills`, `~/.agents/skills` y las del
  proyecto. El aislamiento real es la allowlist de `permissions`: `deny *` +
  `allow` por ID + `deny` explícito de las no seleccionadas.
- **AGENTS.md**: `OPENCODE_DISABLE_PROJECT_CONFIG=1` también desactiva los
  `AGENTS.md` del proyecto. Hay que generar un `AGENTS.md` combinado (global +
  perfil + repo + issue) en el `xdg/opencode/` del contexto. Cuidado: ese path
  puede ser un symlink al `AGENTS.md` global; **borrar el symlink antes de
  escribir**, o se corrompe el fichero del usuario.
- MCP runtime: `/api/experimental/mcp/{server}` por location; `remove` es hasta
  reiniciar. Cada contexto tiene su propio servidor, así que queda confinado.
- Sesiones: aisladas por `OPENCODE_DB` del contexto. Mismo `projectID` si
  comparten carpeta; la UI debe usar el `workspaceId`, no el `projectID`.
- Parar un workspace solo para el servidor si ningún otro workspace de la misma
  huella sigue arrancado.
- Parada: SIGTERM y esperar; SIGKILL solo como fallback.
- El perfil principal del workspace está congelado en `profile.lock.json`; abrir
  otro perfil es una acción explícita (`start_profile`) y reaplicar el congelado
  es otra (`reapply_profile`), no un efecto colateral.
- Comandos Tauri: args en camelCase desde JS.

## Decisiones que no conviene reabrir sin motivo

- La evaluación de objetivos usa `generate.decisions`, no heurísticas de texto.
- Multi-run usa un solo proceso de workspace con sesiones en directorios distintos,
  no N procesos.
- El preview no inspecciona el DOM directamente; el selector usa un proxy propio
  loopback (opción D de [`preview-viabilidad.md`](preview-viabilidad.md));
  multiwebview con Wayland (opción B) sigue descartada. CSP y capabilities sin
  cambios.
- Los permisos se responden en el dock; no se relajan en el perfil.
- El template dejó de asociarse al repo o al workspace: es un perfil por sesión,
  con un servidor por (raíz, huella de contexto). Ver
  [`modelo-templates-repos.md`](modelo-templates-repos.md).

## Pendientes reales

1. **Verificación manual** con app Tauri real, entorno gráfico, `opencode` y
   GitHub reales. El checklist reproducible es
   [`verificacion-manual-paridad.md`](verificacion-manual-paridad.md): V-WAY-00/
   V-WAY-01, V-SEL-01, V-GH-01/V-GH-02, V-FEAT-01, V-RACE-01, V-ARCH-01,
   V-PROF-01, V-KEY-01, V-GC-01 y V-TODO-01. No se cuenta como verificado lo que
   no se ejecuta; la PR real exige permiso explícito y repo desechable.
2. **Release**: decidir cuándo salir de `0.x` y probar el pipeline completo
   (`releases.md`). La versión actual es `0.2.2`.
3. **Mantenimiento de dependencias**: repetir `cargo audit`/`pnpm audit` y revisar
   los 4 crates *unmaintained*. Los majors ya están cerrados: `@opencode/client`
   2.4.2 (2026-11-29, +2.76 kB absorbidos con `WorkspaceView` en `lazy()`, bundle
   inicial 409,53 kB / 515) y `sha2` 0.11.2 + `rollup-plugin-visualizer` 7.3.0
   (2026-11-30, con aprobación; npm queda 100% exact-pinned). Dependabot/GHAS y
   los tokens dependen de una persona (`seguridad.md` §«Depende de una persona»);
   `github/codeql-action` v4.39.5 espera al cooldown de 7 días (2026-12-01) o al
   PR del bot.
4. **Verificación manual de la suspensión** (V-SUSP-01) y, si se pide, GC
   automático. La suspensión está entregada; el GC sigue siendo manual.
5. **Huecos de producto conscientes**: OAuth de MCPs remotos desde la UI,
   catálogos HTTP de skills, logs en la UI y empaquetar opencode como sidecar.
   Fuera de alcance: tareas programadas (#16), acceso remoto y móvil, voz,
   walkthrough del diff y marketplace de templates.

## Verificación

```bash
pnpm install
pnpm check          # capas + typecheck + lint + formato + tests
pnpm build
pnpm check:bundle
cd src-tauri
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
```

Última puerta registrada (2026-12-02, `feature/suspension-contextos`):
`pnpm check` 927 tests en 97 ficheros, `pnpm build` correcto con chunk inicial
**410,90 kB / 515 kB**, `cargo test --locked` 147 pasan y 3 ignorados y
`cargo clippy --all-targets --locked -- -D warnings` limpio. Los escenarios que
necesitan GUI y servicios reales no están
cubiertos por esa puerta: van al checklist manual, incluido V-SUSP-01.

### Verificación manual en curso (2026-11-30)

Rama `chore/ejecutar-verificacion` (desde `7ecf526`; commits y
[PR #131](https://github.com/RoberPombo/OpenTemplates/pull/131)). En Wayland
con `opencode` 2.4.2:

- `V-WAY-00` **PASS** y `V-WAY-01` **PASS** (terminal + preview, CSP local/remota,
  estados de probe, persistencia y prompt al agente). Incidencia corregida:
  `Ctrl+`` no abría el terminal con teclado español porque se comparaba el
  carácter (`º`) y no la tecla física; ahora `shortcutMatches` acepta
  `KeyboardEvent.code === "Backquote"` para el atajo `` ` ``.
- `V-SEL-01` **PASS** tras corregir tres incidencias:
  1. `start_proxy` emitía `?token=` y el listener solo aceptaba `?__ot_token=`.
  2. La cookie de sesión no funciona en un iframe cross-site (WebKit bloquea
     cookies de terceros y `SameSite=Strict` no aplica). El token pasó a la
     **ruta** (`/__ot__/t/<token>/…`), con reescritura de URLs absolutas del
     HTML/CSS, runtime para `fetch`/XHR y `Referrer-Policy: no-referrer`.
  3. El prompt al agente filtraba el token; ahora usa la ruta del upstream y
     `sanitizePreviewElement` elimina el prefijo del proxy por si acaso.
  El token sigue visible en la URL del iframe (mitigado con `no-referrer`, sin
  reenviarlo upstream y limpiándolo del prompt); HMR/WS, service workers y
  módulos ESM dinámicos siguen fuera de la fase 1.
- `V-ARCH-01` **PASS** tras corregir la confirmación: `window.confirm` en Tauri
  devuelve `Promise<boolean>` y el puerto `ConfirmDialog` era síncrono, así que
  cancelar se interpretaba como aceptar en **todas** las confirmaciones
  destructivas. Ahora el puerto es asíncrono, `WindowConfirmDialog` espera la
  Promise y los 18 usos hacen `await`. Archivar, restaurar y el filtro funcionan.
- `V-PROF-01` **PASS** en UI/persistencia: «Perfiles», alta rápida con
  validación, duplicar el activo (copia `AGENTS.md`), cambio de perfil del
  workspace con lista de sesiones y badge, borrado con confirmación y vuelta al
  perfil original. El `AGENTS.md` global conserva su SHA-256. La migración y el
  modelo por sesión no se re-ejecutaron a mano; van cubiertos por tests.
- `V-KEY-01` **PASS**: paleta con búsqueda sin tildes, navegación y Escape;
  atajos por defecto (incluido `Ctrl+`` en teclado español), foco en composer sin
  interceptar Enter, Escape con orden terminal→preview; editor con captura,
  conflicto Sustituir/Cancelar, rechazo de teclas sueltas/Shift/reservados,
  Asignar Esc, Restaurar y persistencia tras reiniciar.
- `V-TODO-01` **PASS**: con `experimental.todo` activo y workspace reiniciado, un
  agente real llamó a `todowrite`; el pill mostró progreso y lista expandible, y
  desapareció al desactivar el flag sin tocar el chat.
- `V-GH-01` **PASS** contra un repo privado desechable: solo issues abiertas,
  búsqueda y cambio de repo, `ISSUE.md` con aviso de dato importado, token falso
  redactado como `[credencial oculta]` y cuerpo largo recortado con marca. No se
  escribió nada en GitHub. Repo pendiente de borrar al cerrar los escenarios GH.
- `V-FEAT-01` **PASS** end-to-end en el repo desechable: alta + issue + bootstrap
  (`copy` de `.npmrc`), provisión con worktree/artefactos, coordinador con
  `DECOMPOSITION.md` válido y pasos expandidos, gates de plan/verify, steps
  recon/plan/implement/verify/integrate y borrado con preview/forceDirty. El
  implement generó `package.json` + `test/` (`npm test` 2 pass) y el integrate
  hizo commit local `57e89a1` sin push. Al lanzar integrate cambió el contexto y
  la sesión de verify dio «Session not found» al reabrirse: limitación conocida.
  El borrado quitó worktree y carpeta; la rama se conservó por tener upstream
  `origin/main` (protección).
- `V-RACE-01` **PASS** tras configurar dos modelos: carrera con worktrees, dos
  corridas terminadas, ganadora fusionada en el workspace con `race.txt` staged
  sin commit y perdedora limpiada. Dos incidencias corregidas: (1) al crear los
  worktrees se perdía `session.idle` y la carrera quedaba «ejecutando»; se añadió
  reconciliación periódica vía `session.get`; (2) limpiar una perdedora cuya
  sesión ya no existía marcaba error; ahora es idempotente; (3) el botón
  «Quedarse con esta» usaba una clase en vez de la variante `primary` y no se
  leía; corregido con test. `empty`/`conflict`/`failed` no se provocaron a mano
  (tests).
- `V-GH-02` **PASS** con PR real [#5](https://github.com/RoberPombo/opentemplates-verificacion/pull/5)
  en el repo desechable: commit explícito, hook roto detiene sin push, push `-u`,
  PR con base `main`/head `test-github`, título/cuerpo generados y editables,
  comentario enviado al agente. Incidencia corregida: una rama con upstream
  heredado (`origin/main`) hacía `git push` normal y fallaba; ahora `pushTarget`
  y `git.rs` detectan el desajuste y publican con `push -u origin <rama>`. PR
  cerrada, rama remota borrada y clon local eliminado; el repo de GitHub queda
  pendiente de borrar porque el token no tiene `delete_repo`.
- `V-GC-01` **PASS**: vista previa de contextos sin efectos, cancelar no borra y
  el borrado confirmado de 3 huérfanos liberó 68 MB (11→8 contextos) sin tocar
  los 2 workspaces vivos. Sin GC automático; la suspensión de contextos sigue
  pendiente.

Puerta tras los cambios: `pnpm check` 919 tests, `pnpm build`, `pnpm check:bundle`
409,68 kB / 515 kB, `cargo test --locked` 133 pasan + 2 ignorados, `cargo clippy`
limpio.


## Cómo trabajar

- Rama desde `develop`; commits en español con prefijo convencional; PR a
  `develop` con `pnpm check` en verde.
- Al terminar una entrega, añadir su sección al final de
  [`historial-entregas.md`](historial-entregas.md) y actualizar el estado por
  áreas de este handoff si cambia algo vigente.
- Si la entrega cierra un punto de paridad, actualizar también
  [`estado-plan-paridad.md`](estado-plan-paridad.md) y el checklist manual.
- Verificar los endpoints nuevos contra un `opencode serve` real con entorno
  limpio (`env -i PATH=... HOME=/tmp/x XDG_CONFIG_HOME=/tmp/x/xdg
  OPENCODE_DB=/tmp/x/db OPENCODE_SERVER_PASSWORD=test opencode serve --port 462X
  --hostname 127.0.0.1`, auth Basic `opencode:test`); el shell hereda variables de
  OpenChamber que rompen la autenticación.
- Cambios de estructura documental (nuevos ficheros, mudanzas de secciones) se
  anotan en este handoff y en [`README.md`](README.md).

## No hacer

- No volver a activar la config del proyecto para «recuperar» `AGENTS.md`.
- No escribir a través del symlink del `AGENTS.md` global.
- No usar el `projectID` de opencode como clave de workspace.
- No borrar ramas al eliminar un workspace; el borrado de ramas es exclusivo del
  borrado de una feature y pasa por su preview.
- No relajar CSP ni capabilities para el preview o el selector.
- No commitear, publicar ni crear PRs/issues sin permiso explícito.
