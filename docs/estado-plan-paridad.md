# Estado del plan de paridad con OpenChamber / OpenCode Desktop

Instantánea para retomar el trabajo sin releer sesiones. Actualizada: 2026-12-02,
sobre `develop` en `f1c32b5` (PR #131 mergeado), versión `0.2.2`.

**Paridad funcional y verificación manual cerradas**: las 15 features de las
fases 1 y 2 están entregadas y mergeadas en `develop`, y el checklist manual
quedó **PASS en todos los escenarios** entre el 2026-11-30 y el 2026-12-02. Lo
que sigue abierto no son entregas ni comprobaciones pendientes, sino **release**,
**mantenimiento de dependencias** y **suspensión de contextos**. El estado
vigente por áreas está en [`handoff.md`](handoff.md); la cronología, en
[`historial-entregas.md`](historial-entregas.md); el análisis de origen, en
[`analisis-openchamber-opencode-desktop.md`](analisis-openchamber-opencode-desktop.md).

## Qué se ha entregado

| # | Feature | PR | Punto clave |
|---|---|---|---|
| 1 | Historial de sesiones | #27 | `session.list` por `directory`; búsqueda, renombrar y borrar |
| 2 | Permisos y preguntas | #28 | `permission.list/reply` + `session.form.*` en un dock sobre el composer |
| 3 | Diff y ficheros | #33 | `session.diff` + `vcs.*` + `file.*`; pestañas del Inspector |
| 4 | Comandos y skills | #34 | `command.list` + `session.command`; menú `/` en el composer |
| 5 | Pill de todos | #126 | Flag `experimental.todo` y progreso del stream con respaldo del historial |
| 6 | Notificaciones | #35 | `tauri-plugin-notification`; solo sin foco y con throttle |
| 7 | Uso por workspace | #36 | `session.stats`; rangos, desglose por modelo y presupuesto |
| 8 | Export/import/fork | #37 | `session.export/import/fork` + comandos Tauri de JSON |
| 9 | Terminal | #38 | PTY por WebSocket con ticket + xterm |
| 10 | Multi-run y fusión | #40, #115 | N sesiones en worktrees del mismo servidor; fusión de la ganadora |
| 11 | Objetivos de sesión | #39 | `generate.decisions` (`continue`/`done`/`blocked`) con guardas duras |
| 12 | Git y PR | #42 | Stage selectivo, commit, push y tarjeta de PR con `gh` |
| 13 | Preview y selector | #43, #120 | Dock inferior; selector con proxy loopback propio (fase 1) |
| 14 | Paleta, atajos y temas | #41, #125 | Catálogo declarativo, editor de atajos y tokens de tema |
| 15 | MCP en caliente | #38 | `mcp.connect/disconnect` por contexto |

Entregas posteriores que completan el modelo (no formaban parte de la lista de
paridad): contextos por huella y perfiles (#60), coordinador de features (#62),
ajustes unificados (#63), sesiones por step (#116), borrado de features (#117),
candidatos de bootstrap (#118), issues de GitHub en el alta (#119), archivar
sesiones (#121), reparar workspaces `missing` (#122), alta rápida de perfiles
(#123) y GC manual de contextos (#124). El detalle de cada una está en el
historial.

Decisiones que conviene no reabrir sin motivo:

- La evaluación de objetivos usa `generate.decisions`, no heurísticas de texto.
- Multi-run usa un solo proceso de workspace con sesiones en directorios distintos,
  no N procesos.
- El preview no inspecciona el DOM directamente; el selector usa un proxy propio
  loopback (opción D de [`preview-viabilidad.md`](preview-viabilidad.md));
  multiwebview con Wayland (opción B) sigue descartada. CSP y capabilities sin
  cambios.
- Los permisos se responden en el dock; no se relajan en el perfil.
- El perfil es por sesión y el servidor va por (raíz, huella), no por workspace.
  Ver [`modelo-templates-repos.md`](modelo-templates-repos.md).
- El motor es opencode. Pi se evaluó el 2026-11-30 y no compensa sustituirlo
  ahora; las condiciones para revisarlo están en
  [`decision-motor-pi-2026-12-02.md`](decision-motor-pi-2026-12-02.md).

## Qué queda de verdad

La **verificación manual** ya no es un pendiente: se ejecutó entre el 2026-11-30 y
el 2026-12-02 con app Tauri real, Wayland, `opencode` 2.4.2 y GitHub real. Todos
los escenarios del [checklist](verificacion-manual-paridad.md) están en **PASS**
(V-WAY, V-SEL, V-GH-01/02, V-FEAT-01, V-RACE, V-ARCH, V-PROF, V-KEY, V-GC y
V-TODO); las incidencias que aparecieron se corrigieron en la PR #131. Queda:

1. **Release**. Seguir en `0.x` hasta decidir la `1.0.0`; probar el pipeline
   completo y el updater con una release real. Ver [`releases.md`](releases.md).
2. **Mantenimiento de dependencias**. Repetir `cargo audit`/`pnpm audit` y revisar
   los 4 crates *unmaintained* sin fix (`chrono`, `zbus_names`, `zvariant`,
   `zvariant_derive`). Los majors ya están cerrados: `@opencode/client 2.4.2`
   (+2.76 kB absorbidos con `WorkspaceView` en `lazy()`; bundle inicial
   409,53 kB / 515) y `sha2` 0.11.2 + `rollup-plugin-visualizer` 7.3.0 el
   2026-11-30 con aprobación. Dependabot, GHAS y los tokens de firma dependen de
   una persona: ver [`seguridad.md`](seguridad.md) §«Depende de una persona» y
   [`auditoria-seguridad-2026-11-29.md`](auditoria-seguridad-2026-11-29.md).
3. **Suspensión de contextos inactivos**. El GC actual es manual; no hay
   suspensión ni recolección automática.
4. **Huecos de producto conscientes**: OAuth de MCPs remotos desde la UI,
   catálogos HTTP de skills, logs en la UI y empaquetar opencode como sidecar.
   La fase 2 del preview (screenshot, consola y HMR) no está autorizada.

Fuera de alcance a propósito: tareas programadas (#16), acceso remoto y móvil,
voz, walkthrough del diff y marketplace de templates
([`analisis-openchamber-opencode-desktop.md`](analisis-openchamber-opencode-desktop.md)
§«Cierre del plan de paridad»).

## Puerta y verificación

Última puerta completa registrada (2026-12-02, verificación en
`chore/ejecutar-verificacion`, PR #131):

- `pnpm check`: typecheck, lint, formato y **919 tests** en 95 ficheros.
- `pnpm build` correcto; `pnpm check:bundle` **409,68 kB / 515 kB**.
- `cargo test --locked`: **133 pasan, 2 ignorados**.
- `cargo clippy --all-targets --locked -- -D warnings`: limpio.

La parte que CI no cubre —GUI, Wayland, `opencode` real y escritura en GitHub— se
ejecutó a mano en esa misma rama y quedó en **PASS**. Fechas, plataforma y
evidencia por escenario están en
[`verificacion-manual-paridad.md`](verificacion-manual-paridad.md); los pasos de
CSP y arranque, en [`seguridad.md`](seguridad.md). La auditoría de dependencias
más reciente sigue siendo la de 2026-11-29
([`auditoria-seguridad-2026-11-29.md`](auditoria-seguridad-2026-11-29.md)).

## Cómo retomar

```bash
git switch develop && git pull
pnpm install
pnpm check
cd src-tauri && cargo test --locked
```

Para una feature nueva: rama desde `develop`, commits en español con prefijo
convencional, `pnpm check` en verde, PR a `develop` y actualizar
[`handoff.md`](handoff.md) y [`historial-entregas.md`](historial-entregas.md).
Verificar los endpoints nuevos contra un `opencode serve` real con entorno limpio
(`env -i PATH=... HOME=/tmp/x XDG_CONFIG_HOME=/tmp/x/xdg OPENCODE_DB=/tmp/x/db
OPENCODE_SERVER_PASSWORD=test opencode serve --port 462X --hostname 127.0.0.1`,
auth Basic `opencode:test`); el shell hereda variables de OpenChamber que rompen la
autenticación.
