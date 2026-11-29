# Estado del plan de paridad con OpenChamber / OpenCode Desktop

Instantánea para retomar el trabajo sin releer las sesiones. Actualizado: 2026-11-29,
sobre `feature/pill-todos` (desde `origin/develop` en `a9c9d6a`).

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
persistido como respaldo. Entregado en el PR #126; pendiente de revisión y merge.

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
GitHub con `gh`, selector de elemento en preview; **archivar sesiones** en
`feature/archivar-sesiones`; **reparar workspaces `missing`**; **alta rápida de
perfiles y perfil de cada sesión** en `feature/perfiles-alta-rapida`; **editor de
atajos** en `feature/editor-atajos`; **pill de todos** en `feature/pill-todos`; ver
`docs/handoff.md`). El **modelo y agente por sesión** ya funciona con
`switchModel`/`switchAgent`.

Fuera de alcance a propósito: tareas programadas (#16), acceso remoto y móvil, voz,
walkthrough del diff y marketplace de templates.

## Lo que no está verificado a mano

- Crear la PR desde la tarjeta de #42 contra GitHub real (los comandos y checks se
  validaron con mocks; la PR de esa entrega se abrió con `gh` desde la terminal).
- Recorrer el preview de #43 en un workspace con datos reales (solo se comprobó que
  el iframe pinta con la CSP nueva).
- La app completa en Wayland con terminal y preview abiertos a la vez.
- El selector de issues con `gh` contra un GitHub real: se validó con JSON
  simulado y un script falso.
- El pill de todos contra un agente real que llame a `todowrite`: el esquema y los
  eventos se verificaron en el schema y el binario opencode v2.4.2, y la lógica se
  cubrió con tests, pero falta una sesión real con el flag activo.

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
