# Estado del plan de paridad con OpenChamber / OpenCode Desktop

Instantánea para retomar el trabajo sin releer las sesiones. Actualizado: 2026-11-29,
sobre `chore/verificacion-paridad` (desde `origin/develop` en `a104bf0`; PR #126
incluido).

**Paridad funcional cerrada**: no queda ninguna entrega pendiente de la lista
inicial. La **verificación manual** (lo que no se puede validar en CI ni con
dobles) está recogida en checklist reproducible en
`docs/verificacion-manual-paridad.md`; lo automatizado está en verde (ver
§«Lo que no está verificado a mano»).

El análisis de origen está en `docs/analisis-openchamber-opencode-desktop.md` y el
detalle de cada entrega, en `docs/handoff.md` (secciones «Estado tras #N»).

## Qué se ha entregado

13 de las 15 features de la fase 1 y 2, todas mergeadas en `develop`:

| PR | Feature | Punto clave de la implementación |
|---|---|---|
| #27 | Historial de sesiones | `session.list` por `directory`; panel con búsqueda, renombrar y borrar |
| #28 | Permisos y preguntas | `permission.list/reply` + `session.form.*` en un dock sobre el composer |
| #33 | Diff y ficheros | `session.diff` + `vcs.*` + `file.*`; pestañas en el Inspector |
| #34 | Comandos y skills | `command.list` + `session.command`; menú `/` en el composer |
| #35 | Notificaciones | `tauri-plugin-notification`; solo sin foco y con throttle |
| #36 | Uso por workspace | `session.stats`; rangos, desglose por modelo y presupuesto |
| #37 | Export/import/fork | `session.export/import/fork`; comandos Tauri para leer/escribir JSON |
| #38 | Terminal y MCP | PTY por WebSocket con ticket + xterm; `mcp.connect/disconnect` |
| #39 | Objetivos de sesión | `generate.decisions` (continue/done/blocked) con guardas duras |
| #40 | Multi-run | N sesiones en worktrees distintos del mismo servidor; elegir ganadora |
| #41 | Paleta, atajos y temas | Catálogo declarativo de acciones + tokens de tema claro/oscuro |
| #42 | Git y PR | Stage selectivo, commit, push y tarjeta de PR con `gh` |
| #43 | Preview | Dock inferior con URL/puerto, dispositivos y envío al agente |

Además, **pill de todos del agente** en `feature/pill-todos`: flag experimental
`experimental.todo` por workspace, apagado por defecto, y pill en el chat con
progreso y lista expandible. Se reconstruye del stream correlacionando
`session.tool.input.started` con `session.tool.called`/`success`, con el historial
persistido como respaldo. Entregado y mergeado en `develop` (PR #126, `a104bf0`);
pendiente de verificación manual contra un agente real con el flag activo
(checklist `docs/verificacion-manual-paridad.md` V-TODO-01).

Decisiones que conviene no reabrir sin motivo:

- La evaluación de objetivos usa `generate.decisions`, no heurísticas de texto.
- Multi-run usa un solo proceso de workspace con sesiones en directorios distintos,
  no N procesos.
- El preview no inspecciona el DOM directamente; el selector de elemento usa
  un proxy propio loopback que inyecta script (`docs/preview-viabilidad.md`,
  opción D); multiwebview con Wayland (opción B) sigue descartada. CSP y
  capabilities sin cambios.
- Los permisos se responden en el dock; no se relajan en el perfil.

## Cambio de modelo en curso

El template deja de asociarse al repo o al workspace y pasa a ser un **perfil por
sesión**, con un servidor por (raíz, huella de contexto). El diseño y las fases
están en `docs/modelo-templates-repos.md`. Orden: 1) store de contextos por huella y
migración desde `workspaces/<id>`, 2) perfil por sesión, 3) proyectos y repos,
4) worktrees e issues, 5) GC y suspensión. El store de contextos por huella y el
perfil por sesión están entregados: el editor y los overrides ya cuelgan del perfil
y del contexto, no de `templateId`.

El GC de contextos está entregado como **recolección manual** en Ajustes → Sistema →
Contextos: vista previa de contextos sin uso (hash, raíz, tamaño y última
actualización), confirmación explícita y borrado revalidado en Rust, con servidor
huérfano parado antes y servidor activo bloqueado. No hay GC automático; la
suspensión de contextos inactivos sigue pendiente.

Fase 1 entregada: huella, `contexts/<huella>`, servidores compartidos por huella,
refcount al parar/borrar y copia de la DB legada al contexto.

Fase 2 entregada: el template pasa a llamarse **perfil** en tipos, comandos, UI y
persistencia (`profiles.json`, `profiles/<id>/`, `profile.lock.json`,
`profileId`). La migración lee `templates.json`, `templates/` y `template.lock.json`
como fallback y reescribe el formato nuevo. Además, el modelo deja de entrar en la
huella: se pasa al crear cada sesión y el contexto lo usa solo como fallback.
Fase 5 entregada: `start_profile` materializa un perfil distinto sin tocar el
congelado del workspace; la cabecera del workspace permite cambiar de perfil,
arranca su contexto y cambia la lista de sesiones. Cada contexto tiene sus claves
de sesión, modelo y agente, así que dos perfiles no comparten historial. El
selector incluye alta rápida («Nuevo perfil», con opción de duplicar el activo) y
la lista de sesiones marca con un badge el perfil con el que se creó cada una.

## Qué queda

No queda ninguna entrega de la lista inicial. Entregas ya mergeadas o
implementadas retiradas de la lista (fusionar la ganadora de una carrera, issues de
GitHub con `gh`, selector de elemento en preview; **archivar sesiones** mergeado
en `develop` (PR #121); **reparar workspaces `missing`**; **alta rápida de perfiles
y perfil de cada sesión** en `feature/perfiles-alta-rapida`; **editor de atajos**
mergeado en `develop` (PR #125); **pill de todos** mergeado en `develop` (PR #126);
ver `docs/handoff.md`). El **modelo y agente por sesión** ya funciona
con `switchModel`/`switchAgent`.

Fuera de alcance a propósito: tareas programadas (#16), acceso remoto y móvil, voz,
walkthrough del diff y marketplace de templates.

## Lo que no está verificado a mano

La **paridad funcional está cerrada** (ninguna entrega pendiente), pero lo que
sigue **no está verificado a mano** porque necesita app Tauri real, entorno
gráfico (Wayland), `opencode` real y/o GitHub real. Hay checklist reproducible
con precondiciones, pasos, resultado esperado y registro en
**`docs/verificacion-manual-paridad.md`**. No se da por verificado lo que no se
ejecuta; **nada se commitea ni publica sin permiso explícito**.

### Puerta automatizada (ejecutada en `chore/verificacion-paridad`, 2026-11-29)

- `pnpm check` en verde: capas (159 ficheros), typecheck, lint, formato y
  **913 tests** en 95 ficheros.
- `pnpm build` en verde (`tsc` + `vite build`); `pnpm check:bundle` **513,65 kB /
  515 kB**.
- `cargo test` en `src-tauri`: **131 pasan, 2 ignorados**.
- `cargo clippy --all-targets -- -D warnings` limpio (tras corregir
  `SOURCE_NAME` no usada y `!…is_ok()`→`is_err()` en `preview_proxy.rs`).
- `pnpm tauri dev` **compila y arranca** (Vite + `target/debug/opentemplates`;
  `opencode` v2.4.2). En este entorno **sin GUI válido no se abre la ventana**
  (host: `GLib-GIO-ERROR` esquema `org.gnome.settings-daemon.plugins.xsettings`
  key `antialiasing`; con `GDK_BACKEND=x11`, sandbox `libpthread`); no es fallo
  de la app; pasos manuales en `docs/seguridad.md` y checklist V-WAY-00/V-WAY-01.
- `gh` responde en **lectura**; **no** se creó ningún issue/PR ni se publicó
  nada. `gh auth` real y escritura se verifican en el checklist (V-GH-01/V-GH-02).

### Escenarios manuales pendientes (checklist `docs/verificacion-manual-paridad.md`)

- **V-WAY-00/V-WAY-01 — app abre + preview en Wayland** con terminal y dock
  abiertos; preview local en workspace con datos reales; CSP `frame-src`
  localhost; remoto bloqueado; sin IPC remoto; sin multiwebview; probe/
  `Reintentar`/`frameBlocked`; prompt al agente. (Original: PR real + preview
  #43 en datos reales + Wayland; `docs/seguridad.md`.)
- **V-SEL-01 — selector de elemento en preview** (proxy propio loopback,
  inyección, `postMessage` validado, Escape restaura, sin CSP/capabilities
  cambios; Fase 2 screenshot/consola/HMR no autorizada). Original: selector no
  verificado a mano (`docs/seguridad.md`, handoff selector Fase 1).
- **V-GH-01 — issues de GitHub con `gh` real** (lista OPEN, búsqueda, reintento,
  «Sin issue», saneado `[credencial oculta]`, `ISSUE.md`, token no filtrado, sin
  escritura). Original: validado con JSON simulado/script falso.
- **V-GH-02 — crear PR real desde la tarjeta** (#42; stage selectivo, guardas
  sin `--force`/`--no-verify`, hook fallido detiene, push correcto, PR
  base/título/cuerpo/borrador editables, checks/revisiones/comentarios, enviar
  al agente recortado). **Requiere permiso explícito; repo desechable.**
  Original: validado con mocks; PR abierta con `gh` desde terminal.
- **V-FEAT-01 — flujo completo de feature con worktrees** (issue → bootstrap →
  provisión → coordinador → steps → borrado; multirepo; gates; reanudación;
  artefactos; borrado seguro). Original: validado con dobles/repos temporales.
- **V-RACE-01 — carrera con fusión de ganadora** (multi-run; `merged`/`empty`/
  `conflict`/`failed`; ancestro común; `git apply --check`; staged sin commit;
  limpieza condicional; reintento; sin worktrees no fusiona). Original:
  validado con tests; sin app contra worktrees reales.
- **V-ARCH-01 — archivar/desarchivar sesiones** (sin borrar; confirmar archivar
  no restaurar; no activa; `archived`; eventos). Original: no verificado a mano.
- **V-PROF-01 — perfiles** (perfil por sesión; `start_profile`; alta rápida +
  duplicar; aislamiento; migración templates→perfiles; `reapply_profile`; no
  tocar AGENTS.md global). Original: no verificado a mano.
- **V-KEY-01 — atajos** (paleta `Ctrl/Cmd+K`; atajos por defecto; editor;
  conflicto `Sustituir`; rechazo; reservados; `Asignar Esc`; restaurar;
  `opentemplates:shortcuts`; no rompe escritura). Original: no verificado a
  mano.
- **V-GC-01 — GC de contextos** (manual Ajustes→Sistema→Contextos; candidatos;
  confirmación; revalida; huérfano parado; bloqueado; `deleted/skipped/errors/
  freedBytes`; sin GC automático; suspensión pendiente). Original: no verificado
  a mano.
- **V-TODO-01 — pill de todos** contra agente real que llame `todowrite` con
  `experimental.todo`. Original: schema + binario v2.4.2 + tests; falta sesión
  real con flag activo.

### Entorno para ejecutar lo manual

Sesión gráfica real (Wayland para V-WAY-01; no forzar `GDK_BACKEND=x11`),
`pnpm tauri dev`, `opencode` v2.4.2, `gh auth login`, repo desechable, datos
reales, permiso explícito para lo que publica. `docs/seguridad.md` §«CSP del
preview»/§«Proxy del preview…»; nota `docs/seguridad.md` §«Pendiente»: **CSP no
verificable en CI; arranque manual con entorno gráfico pendiente** (en esta
máquina no se abre la ventana). En app no se relaja CSP ni capabilities.

## Cómo retomar

```bash
git checkout develop && git pull
pnpm install
pnpm check          # typecheck + lint + format + tests
cd src-tauri && cargo test
```

Para una feature nueva: rama desde `develop`, commits en español con prefijo
convencional, `pnpm check` en verde, PR a `develop` y actualizar `docs/handoff.md`.
Verificar los endpoints nuevos contra un `opencode serve` real con env limpio
(`env -i PATH=... HOME=/tmp/x XDG_CONFIG_HOME=/tmp/x/xdg OPENCODE_DB=/tmp/x/db
OPENCODE_SERVER_PASSWORD=test opencode serve --port 462X --hostname 127.0.0.1`,
auth Basic `opencode:test`); el shell hereda variables de OpenChamber que rompen la
autenticación.
