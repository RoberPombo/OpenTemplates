# Historial de entregas

Registro cronológico de las entregas de OpenTemplates, separado del
[`handoff.md`](handoff.md) para que el estado vigente no se mezcle con la
historia. Cada sección es la instantánea de su entrega —rama, decisiones,
pruebas y límites de ese momento—; el estado actual por áreas está en el
handoff y el cierre de paridad en [`estado-plan-paridad.md`](estado-plan-paridad.md).

**Regla**: este fichero solo crece. Una entrega nueva se añade al final con su
PR y su fecha; no se reescribe el pasado salvo que una afirmación sea falsa.

## Índice por entrega

| PR / hito | Entrega | Sección |
|---|---|---|
| — | Primera entrega: store v2, biblioteca, perfiles, repos, worktrees y wizard | [Estado tras la primera entrega](#estado-tras-la-primera-entrega) |
| #42 | Git y PR (feature #12) | [Estado tras #12](#estado-tras-12-flujo-git-y-pull-request) |
| #43 | Preview de la app en marcha (feature #13) | [Estado tras #13](#estado-tras-13-preview-de-la-app-en-marcha) |
| #60 | Contextos compartidos por huella y perfiles | [Contextos por huella](#estado-tras-contextos-por-huella-fase-1) · [Templates → perfiles](#estado-tras-renombrar-templates-a-perfiles-fase-2) · [Perfil por sesión](#estado-tras-perfil-por-sesión-fase-5) |
| #123 | Alta rápida de perfiles y perfil de cada sesión | [Alta rápida](#estado-tras-alta-rápida-de-perfiles-y-perfil-de-sesión) |
| #115 | Fusionar la ganadora de una carrera | [Fusión de la ganadora](#estado-tras-fusionar-la-ganadora-de-una-carrera) |
| #116 | Sesiones por step del flujo de features | [Sesiones por step](#estado-tras-sesiones-por-step) |
| #117 | Borrar una feature (worktrees y ramas) | [Borrar feature](#estado-tras-borrar-una-feature-worktrees-y-ramas) |
| #118 | Candidatos de bootstrap por repo | [Candidatos de bootstrap](#estado-tras-detectar-candidatos-de-bootstrap) |
| #119 | Elegir issues de GitHub con `gh` en el alta | [Issues de GitHub](#estado-tras-elegir-issues-de-github-en-el-alta) |
| #120 | Selector de elemento en preview (fase 1) | [Selector de elemento](#estado-tras-selector-de-elemento-en-preview-fase-1) |
| #121 | Archivar y desarchivar sesiones | [Archivar sesiones](#estado-tras-archivar-sesiones) |
| #122 | Reparar workspaces `missing` | [Reparar workspaces](#estado-tras-reparar-workspaces-missing) |
| #124 | GC manual de contextos | [GC de contextos](#estado-tras-gc-de-contextos) |
| #126 | Pill de todos del agente | [Pill de todos](#estado-tras-pill-de-todos-del-agente) |
| #127 | Verificación manual de paridad | [Verificación de paridad](#estado-tras-verificación-de-paridad) |
| #128 | Auditoría de seguridad y dependencias (2026-11-29) | [Auditoría de seguridad](#estado-tras-auditoría-de-seguridad-y-dependencias-2026-11-29) |
| #138 | Mantenimiento de dependencias (2026-12-07) | [Mantenimiento](#mantenimiento-de-dependencias-2026-12-07) |
| #141 | Catálogo de MCPs con fuentes JSON | [Catálogo de MCPs](#catálogo-de-mcps-2026-12-08) |
| #142 | Catálogo de plugins con fuentes JSON | [Catálogo de plugins](#catálogo-de-plugins-2026-12-08) |
| #155 | Mantenimiento de dependencias (2026-12-18) | [Mantenimiento](#mantenimiento-de-dependencias-2026-12-18) |
| #168 | Visor de logs de sesión (T2 opencode 2.6) | [Logs de sesión](#visor-de-logs-de-sesión-2026-12-24) |
| — | Handoff manual, política de modelos y delegación acotada | [Handoff, política y delegación](#handoff-política-de-modelos-y-delegación-2026-12-29) |

## Plan original (histórico)

1. **Store v2**: `repos.json`, `templates.json`, `workspaces.json` con
   `repoId`, `templateId`, `templateVersion`, modo, path, rama e issue. Migrar o
   resetear el store v1 (hoy no hay datos).
2. **Biblioteca global + templates**: escanear agents/commands/plugins/skills/MCPs
   globales; CRUD de templates; materializar la config del workspace desde el
   template; `template.lock.json` con la selección congelada.
3. **Repos**: alta con ruta canónica (`git rev-parse --show-toplevel`), remoto,
   provider y rama principal; agrupar workspaces por repo; evitar duplicados.
4. **Worktrees**: `git worktree add -b <rama> <ruta> <base>`, ruta configurable,
   rama editable, colisiones, borrar conservando rama, `worktree prune`.
5. **Wizard**: repo → template → nombre → principal/worktree/issue → crear.
   Aviso si ya hay un workspace activo sobre el mismo checkout principal.
6. **Sesiones**: lista por workspace, crear/cambiar/renombrar/archivar; recordar
   la activa.
7. **Issues**: `gh issue list/view --json ...` con cwd del repo; prefill
   nombre/rama; `ISSUE.md` en la carpeta del workspace; fallback manual.
8. **AGENTS.md combinado** y acción "Reaplicar template".

Primera entrega recomendada: fases 1-4 (store, templates, repos, worktrees) y el
wizard básico. El chat actual se adapta después; no romperlo mientras tanto.

## Estado tras la primera entrega

Implementado (fases 1-4 + wizard básico):

- **Store v2** en `repos.json`, `templates.json`, `workspaces.json` y
  `settings.json` (raíz de worktrees). Migración desde el store v1 con copia
  `workspaces.json.v1.bak`; un store ilegible se aparta como `.broken-<ts>`.
- **Biblioteca global** (`list_library`): agentes, comandos, plugins, skills y
  MCPs de `~/.config/opencode` y compatibles. CRUD de templates (manifiesto +
  `AGENTS.md` + assets propios), con `template.lock.json` congelado por workspace.
- **Materialización**: `opencode.json` sin `mcp/skills/instructions/agents/
  commands/plugins`, con la selección congelada (MCPs, skills, agentes, comandos,
  plugins, modelo, tools y permisos), allowlist de skills y `AGENTS.md` combinado
  (global + template + repo + issue). Nunca se escribe a través del symlink del
  `AGENTS.md` global.
- **Repos**: alta desde carpeta con `git rev-parse --show-toplevel`, remoto,
  provider y rama principal; refresco y agrupación de workspaces por repo.
- **Worktrees**: `git worktree add -b`, ruta configurable
  (`<appdata>/worktrees` por defecto), rama/base/ruta editables, detección de
  colisiones, `fetch` opcional, borrado conservando la rama y `worktree prune`.
- **Wizard**: repo → template → nombre y modo (principal/worktree) → resumen,
  con aviso si ya hay un workspace sobre el mismo checkout principal y opción de
  arrancar al crear.
- **UI de gestión**: repos, templates (selección de biblioteca y AGENTS.md) y
  raíz de worktrees. Ajustes del workspace con «Reaplicar template».
- **Historial de sesiones**: panel lateral del chat (botón «Sesiones») con la
  lista de sesiones del workspace (`session.list` por `directory`), búsqueda por
  título, cambio de sesión, renombrado en línea (`session.update`) y borrado con
  confirmación (`session.remove`). La lista se refresca al crear, renombrar,
  borrar, archivar/restaurar y al terminar cada turno (el coste cambia).
  Archivar por sesión con confirmación (`session.update` `archived: true`; no
  la sesión activa) y modo «Archivadas» (`session.list` `archived: true`) para
  restaurar (`archived: false`); el listado normal excluye archivadas; la lista
  se actualiza al momento y con los eventos `session.archived` /
  `session.unarchived`. Verificado contra opencode
  v2.3.0: `list` devuelve `{data, cursor}` y cada sesión trae `title`, `cost`,
  `tokens` y `time.created/updated`.
- **Dock de permisos y preguntas**: sobre el composer, sin modal. Carga los
  pendientes con `permission.list` y `session.form.list` al montar y al cambiar
  de sesión; sigue `permission.asked/replied` y
  `form.created/replied/cancelled` por SSE. Permisos con «Permitir una vez»,
  «Permitir siempre» y «Rechazar» (`permission.reply`), y preguntas del agente
  como formularios (`session.form.reply/cancel`). Verificado contra opencode
  v2.3.0: `session.form` es un endpoint estable del mismo SDK, así que el dock
  cubre también las preguntas. El estrechado de payloads vive en
  `data/opencodePayloads.ts` y el estado puro en `domain/chat/permissions.ts` y
  `domain/chat/forms.ts`.
- **Panel de cambios y ficheros**: el botón «Cambios» de la cabecera abre el
  Inspector en su pestaña de diff; «Resumen» y «Ficheros» comparten panel. La
  lista tiene estado (añadido/modificado/borrado) y contadores, con dos fuentes:
  `session.diff` para lo que hizo el agente en la sesión y
  `vcs.status`/`vcs.diff` para el árbol de trabajo. El visor pinta el parche
  unificado con numeración y resaltado por línea (sin dependencias nuevas), y el
  árbol de ficheros carga cada carpeta con `file.list` y abre el contenido con
  `file.read` (texto o binario; los ficheros grandes se cortan a 256 KiB). Se
  refresca al cambiar de sesión y al terminar un turno (`session.idle` y
  `session.execution.*`), con debounce de 400 ms para no martillear el servidor.
  La pestaña se recuerda por workspace en `opentemplates:panel-tab:<id>`.
  Verificado contra opencode v2.3.0 real: `session.diff` y `vcs.diff` devuelven
  `{file, patch, additions, deletions, status}`; `vcs.status` omite `patch`;
  `file.list` devuelve `{path, type}` con las carpetas acabadas en `/` y
  `file.read` entrega `Uint8Array`. `file.watch` se deja fuera: el refresco por
  fin de turno ya cubre el caso y evita duplicar watchers por workspace.

- **Comandos y skills en el composer**: al escribir `/` al principio o tras un
  espacio se abre un menú con los comandos del servidor (`command.list`) y las
  skills que el workspace permite (`skill.list` filtrado por `workspace.skills`
  y `disabledSkills`). Tiene filtro incremental (sin distinguir mayúsculas ni
  acentos), navegación con flechas, Enter para elegir, Escape para cerrar y
  anuncio del filtro para lectores de pantalla; el textarea actúa como
  `combobox` con `aria-activedescendant` sobre el `listbox`. El comando elegido
  queda como chip y se envía con `session.command({name, text})`; las skills
  seleccionadas se adjuntan como `skills: [{id}]`. Si solo se elige una skill,
  se envía con `session.prompt` y la misma lista `skills`. La lógica pura vive
  en `domain/chat/commands.ts` y el estrechado en `data/opencodePayloads.ts`.
  Verificado contra opencode v2.3.0 real: `command.list` devuelve
  `{name, description}`; `session.command` expande `$ARGUMENTS` y adjunta el
  contenido de las skills; `session.prompt` acepta la misma lista. Los comandos
  personalizados se descubren en `<ws>/xdg/opencode/command/*.md` (singular).

- **Notificaciones nativas**: avisos del sistema cuando el agente termina un
  turno (`session.idle` y `session.execution.succeeded|failed|interrupted`) o se
  queda esperando una aprobación o una respuesta (`permission.asked` y
  `form.created`). Usa `@tauri-apps/plugin-notification` 2.8.1 con
  `tauri-plugin-notification` registrado en `lib.rs` y `notification:default` en
  la capability de la ventana. El puerto `NotificationGateway` vive en
  `domain/repositories`; el adaptador `TauriNotificationGateway` degrada a no-op
  fuera de Tauri (navegador, `pnpm dev`, tests), así que React nunca carga APIs
  nativas reales. La decisión (tipo de evento, foco, preferencia y throttling)
  es pura y está en `domain/chat/notifications.ts`: el título lleva workspace y
  sesión, el cuerpo lo esencial, y los turnos encadenados de la misma sesión se
  agrupan con 10 s de margen; permisos y preguntas no se throttlean, pero se
  deduplican por `requestId`. El foco se consulta con `document.hasFocus()` en el
  momento del evento. La preferencia es global
  (`opentemplates:notifications`, desactivada por defecto) y su toggle en
  «Ajustes del workspace» pide permiso al activarla, nunca al arrancar. Extra: el
  sidebar marca con un contador los avisos sin ver del workspace y lo limpia al
  seleccionarlo. Limitación conocida: cada workspace mantiene su propio SSE y
  solo se observa el del workspace seleccionado, así que los avisos y la marca
  cubren la sesión activa de ese workspace; para el resto haría falta un
  suscriptor global por servidor.

- **Consumo acumulado por workspace**: la sección «Uso» del Inspector pasa a
  «Consumo del workspace» y consulta `session.stats` con selector de rango
  (7 días, 30 días o total), coste, tokens de entrada/salida/caché, sesiones,
  prompts, pasos/subagentes, días activos, racha, barras de actividad por día
  (últimos 30 días activos) y desglose por modelo ordenado por coste. Los
  límites del proveedor (`usage.limits`) quedan en su propia sección para no
  mezclar el gasto del workspace con las cuotas de la cuenta. Verificado contra
  opencode v2.3.0 real: `session.stats({from, to, timezone, tools})` devuelve
  `{range, sessions, subagents, prompts, steps, tokens{input, output, reasoning,
  cache{read, write}}, cost, tools, activeDays, streak, activity[{date, steps}],
  models[{model{id, providerID}, steps, tokens, cost}]}`; `from`/`to` son epoch
  en ms, `tools: "none"` evita el detalle de tools y `total` omite los extremos.
  La agregación y el formato viven en `domain/chat/usage.ts`
  (`usageStatsInput`, `activityBars`, `sortModelUsage`, `formatCost`,
  `formatTokens`, `formatCount`) y el estrechado en
  `data/opencodePayloads.ts`; sin dependencias de gráficas.
- **Presupuesto mensual por workspace**: campo opcional en «Ajustes del
  workspace» persistido en la preferencia existente
  `opentemplates:budget:<workspaceId>` (no crea store nuevo ni toca la config
  del servidor). El Inspector muestra el gasto frente al umbral, avisa al 80 %
  y al superarlo, y reutiliza las notificaciones nativas de la PR #35: como
  mucho un aviso por umbral y día (`opentemplates:budget-alert:<workspaceId>:<umbral>`),
  solo con la preferencia de avisos activa y la ventana sin foco. Si el coste
  salta varios umbrales a la vez se envía solo el mayor y se marcan todos.

- **Exportar, importar y duplicar sesiones**: el panel de sesiones tiene
  «Exportar» por fila (⤓), «Importar» en la cabecera (⤒) y «Duplicar» (⧉); el
  timeline ofrece «Continuar desde aquí» por mensaje. La exportación pide el
  fichero con el diálogo nativo (`@tauri-apps/plugin-dialog`), escribe con el
  comando Tauri `write_text_file` (solo `.json`; devuelve `false` y la UI pide
  confirmación antes de sobrescribir) y está saneada por defecto: sustituye
  rutas personales (`/home/...`, `/Users/...`, `C:\Users\...`) y del workspace,
  y credenciales conocidas (`sk-`, `ghp_`, `Bearer`, claves de autorización) por
  `<ruta>` y `<credencial>`. La casilla «Exportar sin sanear» deja el JSON tal
  cual. La importación lee con `read_text_file` (tope de 32 MiB) y valida el
  sobre versionado en dominio antes de llamar a `session.import`; la sesión se
  reasocia a la carpeta del workspace actual, se selecciona y la lista se
  refresca. El fork usa `session.fork({sessionID, before})`, selecciona la
  sesión nueva y se bloquea mientras hay un turno en curso. La lógica pura vive
  en `domain/chat/transfer.ts` (formato `opentemplates.session` v1, validación,
  saneado, título de reserva y mensajes de error de importación) y el estrechado
  en `data/opencodePayloads.ts` (`toSessionTransfer`). Verificado contra
  opencode v2.3.0 real: `GET /api/experimental/session/{id}/export` devuelve
  `{info, messages}` sin sanear por defecto; `?sanitize=true` cambia el título y
  la carpeta por `[redacted:session-...]` y **todos** los textos de los mensajes
  por `[redacted:text:...]` (por eso se sanea en dominio y se pide en crudo);
  `session.import` crea la sesión en la `location` indicada y devuelve `409
  ConflictError` si el id existe (y `500` si los ids de mensaje ya están en esa
  base); `session.fork` con `before` corta el historial en ese mensaje.
  Limitación conocida: importar en el workspace del que salió la sesión falla
  por los ids de mensaje; el mensaje de la UI lo explica.

- **Terminal por workspace**: botón «Terminal» en la cabecera del workspace
  (junto a Sesiones/Panel/Cambios) y dock inferior con pestañas por PTY,
  «Nueva», cierre por pestaña y reconexión. Usa `@xterm/xterm` 6.0.0 y
  `@xterm/addon-fit` 0.11.0 (versiones exactas) con su CSS. El PTY se crea con
  `cwd` del proyecto y sin `env`, así hereda el entorno aislado del workspace.
  Cerrar el dock solo cierra el WebSocket, no el PTY; cerrar una pestaña o parar
  el workspace lo termina (al borrar, el borrado ya para el servidor y con él
  sus PTYs, así que no se matan antes de la confirmación). Protocolo verificado
  contra opencode v2.3.0 real: `POST /api/pty/{id}/connect-token` con cabecera
  `x-opencode-ticket: 1` devuelve `{ticket, expires_in: 60}`; el WebSocket es
  `ws://host/api/pty/{id}/connect?location[directory]=<cwd>&ticket=<ticket>`
  (el ticket es de un solo uso y sustituye a la auth básica); los frames de
  texto son salida UTF-8 y también se acepta entrada de texto o binaria; los
  frames binarios que empiezan por `0x00` llevan `{"cursor":N}`, el offset
  absoluto del flujo para reanudar sin duplicar; el tamaño se cambia con
  `pty.update` (`{size:{cols,rows}}`) por HTTP; al terminar el shell el socket
  cierra con `4404` y `session exited`. El puerto `TerminalGateway` está en
  `domain/repositories`; el adaptador (`data/TerminalGateway.ts`) resuelve el
  ticket y las tramas, y `domain/terminal/terminals.ts` concentra pestañas,
  buffer limitado y aritmética de cursor (probada sin WebSocket). Al reconectar
  se pide `cursor = último confirmado + bytes recibidos`; si nunca hubo cursor
  se limpia el buffer local y se deja que el servidor reenvíe lo que retiene.
- **Estado runtime de MCP**: el Inspector muestra el estado real de cada
  servidor (`connected`, `pending`, `disabled`, `failed`, `needs_auth`) con
  etiqueta en español y el error del servidor en la fila (texto en una línea,
  sin ANSI y acotado). Refresca con `mcp.list` al abrir y con los eventos
  `mcp.status.changed`, sin esperar al sondeo de 5 s. Cada fila habilitada tiene
  «Conectar»/«Reintentar» o «Desconectar», que llaman a
  `experimental.mcp.connect/disconnect` (los métodos `mcp.*` están deprecados
  en el SDK 2.3.2); no reescriben la config ni recargan la location, así que no
  reaplican el template. Verificado contra opencode v2.3.0 real con un MCP local
  roto (`/bin/false`): `mcp.list` devuelve
  `{status:"failed", error:"Connection closed: MCP server process exited with code 1"}`,
  `disconnect` lo deja en `{status:"disabled"}` y `connect` lo reintenta.
- **Objetivos de sesión (Session Goals)**: chip en el composer con el objetivo,
  el progreso (`turno N/M`) y el coste; diálogo para definirlo o editarlo
  (texto, límite de turnos con 5 por defecto y límite de coste opcional) y
  controles para pausar, reanudar y quitar. El panel de sesiones marca con
  «objetivo» las que lo tienen activo. Al cerrar un turno (`session.idle` o
  `session.execution.*`) el hook pide una decisión y, si es `continue`, envía un
  prompt breve que recuerda el objetivo; si es `done`/`blocked` para y avisa por
  notificación nativa. Estado en `domain/chat/goals.ts` (texto, estado
  activo/pausado/cumplido/bloqueado/agotado, turnos, coste y tokens acumulados,
  límites y última decisión), persistido por workspace y sesión en
  `prefKeys.goal`; al abrir la app se reanuda si estaba activo y la sesión no
  está ocupada. Guardas probadas: permiso o pregunta pendiente, parada manual,
  turno fallido, decisión repetida sin progreso (misma huella de conversación),
  turnos y coste. Verificado contra opencode v2.3.0 real:
  `POST /api/experimental/generate/decisions` devuelve
  `{data:{answers:[{type:"choice",name,choice,confidence}],cost,tokens}}` y
  **exige un modelo con capacidad de decisión**: el modelo de chat de la sesión
  se rechaza con `422 UnsupportedModelError` («is a chat model, not a decision
  model»). Por eso el hook descubre el modelo con
  `model.list({types:["decision"]})` (en el servidor de prueba,
  `opencode/jev-1.13-free`) y lo usa solo para evaluar; el turno del agente
  sigue con el modelo de la sesión. El fake de tests incorpora
  `generate.decisions`, y el estrechado vive en
  `data/opencodePayloads.ts` (`toGoalDecisionResult`).
- **Carreras multi-run**: botón «Carrera» en la cabecera del workspace. El
  diálogo pide el encargo, de 2 a 5 modelos del catálogo (multi-select buscable),
  agente opcional y «un worktree por corrida» (activado por defecto si el
  proyecto es git y hay raíz de worktrees). Si el catálogo trae precios, muestra
  el coste estimado con el prompt y 1.200 tokens de salida por corrida. Al
  lanzar, crea las corridas en paralelo: worktree propio vía
  `worktree.create({projectID, branch: rama actual, directory: raíz, name})`,
  sesión con `session.create({location:{directory}, agent, model})` y el mismo
  `session.prompt` para todas. Un fallo de worktree, sesión o prompt solo marca
  esa corrida como fallida; las demás siguen. El estado se sigue con el SSE
  existente (`session.execution.*`, `session.idle`, `permission.asked` y
  `form.created`), sin sondeo; al terminar se piden `session.get` (coste y
  tokens), `session.diff` (ficheros y líneas) y `message.list` (resumen). La
  vista de comparación tiene una tarjeta por corrida con modelo, estado, coste,
  duración, tokens, cambios, resumen o error, y acciones «Abrir sesión» (el chat
  la abre y se puede seguir como cualquier otra), «Ver diff» (panel de cambios),
  «Quedarse con esta» y «Descartar». Elegir ganadora pide confirmación, aplica
  sus cambios al workspace (si tiene worktree propio), cierra y elimina las
  sesiones y worktrees de las perdedoras (con `force: true`, sin tocar la rama
  base) y deja intacta la ganadora. Descartar una corrida hace lo mismo solo con
  ella. Al parar o eliminar un workspace con carrera viva se
  avisa; al volver a un workspace la carrera se reconcilia con `session.get`, y
  si la app se cerró, las corridas activas se marcan como fallidas. Estado
  puro en `domain/race/races.ts` (máquina de estados, ganadora, limpieza,
  estimación, serialización, recuperación y resolución de proyecto), hook en
  `presentation/hooks/useRace.ts`, persistencia en
  `opentemplates:race:<workspaceId>` (localStorage) y componentes
  `RaceControls`, `RaceDialog` y `RaceView`. Verificado contra opencode v2.3.0
  real con un solo servidor y dos worktrees: `session.list?directory=` filtra
  por carpeta, `session.diff`, `vcs.status` y `vcs.diff` responden por
  directorio, `session.create` acepta modelo y agente, y `worktree.remove`
  conserva la rama base. Limitaciones conocidas: `worktree.create` deja el
  worktree en HEAD separado (no crea rama por corrida, así que no hay rama que
  conservar más allá de la base); las sesiones de corridas en worktree no salen
  en el panel de sesiones porque este lista el directorio del workspace, se
  abren desde la carrera. La fusión del resultado ganador se añadió después; el
  detalle está en «Estado tras fusionar la ganadora de una carrera».

- **Paleta de comandos, atajos y temas**: `Ctrl/Cmd+K` o el botón discreto
  «Comandos» del sidebar abren una paleta con búsqueda incremental. El catálogo
  es declarativo en `domain/palette/catalog.ts` (ids, grupos, palabras clave,
  atajos y disponibilidad según workspace, servidor y handlers montados) y el
  filtro puntúa prefijo, inicio de palabra y palabras clave, ignorando acentos y
  mayúsculas. La paleta navega con flechas/Home/End, ejecuta con Enter, cierra
  con Escape y expone `listbox`/`option` con `aria-activedescendant`; no añade
  dependencias. Acciones reales: nuevo workspace, ir a los workspaces recientes
  (orden persistido en `prefKeys.recentWorkspaces`), siguiente/anterior, ajustes
  del workspace, nueva sesión, parar turno, exportar la sesión activa saneada,
  definir objetivo, panel del workspace, sesiones, diff/cambios, terminal,
  cerrar el dock activo y lanzar carrera multi-run. Las acciones que dependen de
  estado local se registran con `useCommandAction`
  (`presentation/context/CommandActions.tsx`); las de workspace y navegación se
  resuelven en `App.tsx`. Atajos en `domain/palette/keybindings.ts`:
  `Ctrl/Cmd+K` paleta, `Ctrl/Cmd+N` nueva sesión, `Ctrl/Cmd+.` parar turno,
  `Escape` cerrar dock, `Ctrl/Cmd+Alt+←/→` workspace anterior/siguiente,
  ``Ctrl/Cmd+` `` terminal y `Ctrl/Cmd+Shift+D` diff. Los atajos con modificador
  funcionan con foco en el composer y no interceptan Enter/Shift+Enter ni la
  escritura normal. La página «Atajos» de ajustes usa las combinaciones
  efectivas (por defecto más los overrides del usuario): «Cambiar» captura la
  siguiente pulsación, la muestra formateada y permite guardarla; avisa si choca
  con otra acción y ofrece «Sustituir» (la otra acción se queda sin atajo) o
  «Cancelar»; rechaza teclas sueltas y combinaciones con solo Shift (salvo
  Escape) y avisa de los atajos reservados por el sistema. Los overrides viven en
  `prefKeys.shortcuts` (`opentemplates:shortcuts`) y `useShortcuts` los aplica
  al momento en `App.tsx`, la paleta y la propia página. Cada fila ofrece
  «Restaurar» y el bloque «Restaurar todos»; Escape cancela la captura y un
  botón explícito «Asignar Esc» permite asignarlo.
- **Temas**: `styles.css` ya no contiene hex ni `rgba()`: todos los colores son
  custom properties semánticas (`--surface-2`, `--text-soft`, `--accent-border`,
  `--warning-soft`, etc.) definidas en `domain/theme/themes.ts`. Hay tres temas
  completos (oscuro actual, claro legible y Pitch Black, el tema de VS Code de
  Viktor Qvarfordt con fondo negro puro) y tres acentos (verde, azul y
  violeta). `themeStyle` se aplica en `main.tsx` antes de montar React y hay un
  preload mínimo en `index.html` que fija `data-theme`/`color-scheme`; la
  selección se persiste en `prefKeys.theme` y `prefKeys.accent`. La página
  «Apariencia» de ajustes aplica los cambios al momento y previsualiza todos
  los temas con los tokens del dominio. Los tests comprueban que los tres temas
  y todos los acentos declaran el juego completo de tokens, que ningún token queda
  sin usar, que toda `var(--…)` de la hoja existe, que no hay colores fijos y
  que texto principal, secundario, acentos y estados superan el contraste WCAG
  AA. Verificación visual: `pnpm tauri dev` arranca sin errores y las vistas de
  paleta y ajustes se revisaron en oscuro y claro con capturas headless del
  mismo CSS/componentes.

Pendiente de las fases 5-8:

- Issues de GitHub con `gh` (`ISSUE.md` ya se materializa si llega un `IssueRef`).
- Archivar sesiones (la lista ya no muestra archivadas; falta el gesto).
- Reparar workspaces `missing` recreando su worktree.
- Selector de modelo/agentes por workspace como overrides explícitos (hoy se
  editan en el template y se reaplican).

## Estado tras #12: flujo git y pull request

Implementado sobre el panel de cambios existente (no hay panel nuevo):

- **Estado y commit asistido**: el modo «Working tree» usa ahora un puerto
  `GitGateway` contra comandos Tauri. Muestra rama, upstream, ahead/behind y
  cada fichero con su estado (`A/M/D/R/C/U/…`, incluidos no rastreados y
  conflictos) y resumen de líneas. El checkbox prepara o quita del índice
  (`git add -- <rutas>` / `git restore --staged -- <rutas>`), y el mensaje se
  puede generar con `generate.text` a partir del diff staged.
- **Guardas duras**: el commit solo sale de un botón explícito; nunca se pasa
  `--no-verify` ni `--force`; si falla un hook se muestra su salida y el flujo
  se detiene sin push automático. Antes de commitear se confirman los ficheros
  sin preparar. Sin upstream, el botón publica la rama con `push -u origin
  <rama>` mostrando el nombre; con upstream, hace `git push` normal.
- **Pull request**: tarjeta con estado de `gh`, rama/base, enlace a GitHub,
  checks (con lista de fallidos y sus enlaces), revisiones y comentarios. Si
  `gh` falta o no hay sesión, se muestra el mensaje y el enlace a la
  documentación. La PR se crea con base principal, título y cuerpo editables y
  borrador generado desde los commits de la rama. «Enviar al agente» construye
  un prompt recortado (checks fallidos + revisiones + comentarios) y lo manda a
  la sesión activa con `session.prompt`; sin sesión queda deshabilitado.
- **Backend**: `git.rs` ejecuta git con `cwd` del workspace, argumentos como
  array y timeout de 180 s; `process.rs` centraliza la ejecución con lectura
  paralela de stdout/stderr. `gh.rs` normaliza `gh pr view/checks/create` con
  timeout de 120 s y distingue «no hay PR» de errores de auth/instalación.
  `git status` devuelve porcelain y numstat crudos: el parseo (renombrados,
  borrados, no rastreados, conflictos, `-z`) vive y se prueba en
  `domain/workspace/git.ts`.
- **Verificación**: `pnpm check` en verde (594 tests; nuevos de dominio
  `git.test.ts` y `pullRequest.test.ts`, de componente `ChangesPanel.test.tsx`
  y `PullRequestCard.test.tsx`, y fakes de ambos gateways). `cargo test` en
  verde (32 tests; incluye repo temporal para stage selectivo, hook que falla,
  push con upstream, y argumentos que nunca llevan force/no-verify). No se
  levantó la app contra un GitHub real para crear la PR desde la tarjeta: la
  creación y los checks se validaron con mocks; la PR de esta entrega se abrió
  con `gh` desde la terminal.

Pendiente relacionado: issues de GitHub y las acciones de worktree que ya
estaban en la lista anterior.

## Estado tras #13: preview de la app en marcha

Implementado como dock inferior por workspace, junto al terminal, sin panel
nuevo. Decisión de viabilidad y coste de las alternativas en
`docs/preview-viabilidad.md`.

- **Acceso**: botón «Vista» en la cabecera del workspace, entrada «Vista previa
  de la app» en la paleta (#41) y atajo `Ctrl/Cmd+Shift+V`. El dock abierto se
  recuerda en `opentemplates:preview`; Escape lo cierra después del terminal.
- **URL por workspace**: campo de URL o puerto (acepta `5173`, `:5173`,
  `localhost:5173` o una URL http/https) con `Aplicar`, `Recargar` y `Abrir` en
  el navegador externo. El último valor se guarda en
  `opentemplates:preview-url:<workspaceId>`; el tamaño de dispositivo
  (escritorio 1440×900, tablet 834×1112, móvil 390×844) en
  `opentemplates:preview-device:<workspaceId>`.
- **Estado antes de pintar**: `preview_probe` (Rust) sondea la URL con timeout,
  sin CORS, y devuelve `{ok, status, title, error, frameBlocked, verified}`.
  Mientras comprueba se muestra «Comprobando…», nunca un iframe en blanco. Si no
  hay servidor, el mensaje concreto («No hay nadie escuchando en host:puerto…»)
  y botones «Reintentar»/«Abrir en el navegador». Si hay respuesta, se pinta el
  iframe; si el servidor manda `X-Frame-Options` o `frame-ancestors`, se avisa
  de que el marco puede quedar vacío. `https` solo comprueba que el puerto
  acepta conexión (no se inspecciona TLS).
- **Enviar al agente**: con URL, workspace, ruta local, tamaño, estado y la
  petición del usuario compone un prompt numerado, recortado a 900 caracteres,
  y lo manda con `session.prompt` a la sesión activa del workspace (el mismo
  `sessionId` que usa el chat). Sin sesión el botón queda deshabilitado y se
  explica. El iframe no aporta screenshot, estilos ni errores de consola porque
  es de otro origen: **el selector de elemento no está implementado**. Se
  necesitaría un proxy propio que sirva el preview desde el mismo origen e
  inyecte el script, o multiwebview, que hoy no funciona en Wayland con wry
  0.57.3 (solo X11) y cambia el modelo de ventanas.
- **Verificación**: `pnpm check` en verde (616 tests; nuevos de dominio
  `preview.test.ts` y de componente `PreviewDock.test.tsx`, más el botón en
  `WorkspaceView.test.tsx` y un fake de gateway). `cargo test` en verde (39
  tests; nuevos de `preview.rs`, incluido un servidor HTTP local y un puerto
  cerrado). `cargo clippy --all-targets -- -D warnings` en verde. Prueba manual
  con `pnpm dev` real en `127.0.0.1:1420`: el sondeo devuelve `ok`, HTTP 200,
  título «OpenTemplates» y `frameBlocked: false`. También se arrancó la app
  completa (`GDK_BACKEND=x11 pnpm tauri dev`) con un servidor real en
  `localhost:5173` y se comprobó en una captura de la ventana que un iframe con
  la nueva CSP pinta la página (temporalmente para la prueba, retirado después).
  El flujo del dock (estados, URL, dispositivo, envío) se valida con fakes en
  componente; no se recorrió a mano un workspace real porque el store de prueba
  estaba vacío.

Pendiente relacionado: selector de elemento (requiere proxy propio o
multiwebview con soporte Wayland), screenshot/consola y captura de una región.

## Estado tras contextos por huella (fase 1)

- `context.rs`: huella SHA-256 (versión 1) sobre raíz del proyecto + config
  renderizada + AGENTS.md combinado. Store en `<appdata>/contexts/<huella>/` con
  `context.json` (raíz, workspaces, timestamps) y refcount attach/detach.
- `config.rs`: `plan()` y `write_plan()` separados; el plan se calcula una vez y
  sirve tanto para la huella como para materializar.
- Servidores indexados por huella (no por workspace). `ServerInfo.contextHash`
  identifica el contexto; `workspace_status` devuelve una entrada por workspace
  compartido para no cambiar la UI. Parar o borrar desengancha solo ese workspace
  y mata el proceso cuando el contexto queda vacío.
- Migración: al primer arranque de un workspace se copian sus `opencode.db*`
  legados al contexto para conservar las sesiones.
- `Workspace.contextHash` se persiste; reaplicar o cambiar la selección produce
  otra huella y las sesiones nuevas van al contexto nuevo.
- Verificación: `cargo test` en verde (41 tests; nuevos de `context.rs`),
  `pnpm check` en verde (616 tests).
- Pendiente de la fase 2: el modelo por defecto sigue entrando en la huella
  (hace de fallback del servidor); perfiles por sesión y agente; badge de
  «comparte servidor»; GC de contextos sin uso.

## Estado tras renombrar templates a perfiles (fase 2)

- Rust: `templates.rs` → `profiles.rs`; `ProfileManifest`, `ProfileLock`,
  `Workspace.profileId/profileVersion`, `AppSettings.defaultProfileId`. Comandos
  `list_profiles`, `save_profile`, `delete_profile`, `profile_agents_md`,
  `save_profile_agents_md` y `reapply_profile`.
- Persistencia: `profiles.json`, `profiles/<id>/profile.json` y
  `profile.lock.json`. Al arrancar se migra `templates.json` (se reescribe), el
  directorio `templates/` (renombrado) y las rutas absolutas guardadas en
  `workspaces.json` y en los locks (`templates/…` → `profiles/…`). Los manifiestos
  y locks antiguos se leen como fallback.
- Frontend: tipos y gateway `Profile*`, `profileId`, `defaultProfileId`, pestaña y
  textos «Perfil/Perfiles». Las claves de preferencias siguen siendo
  `opentemplates:*`.
- Los assets de un perfil llevan `source: "profile"`; los locks antiguos conservan
  `template` como etiqueta hasta reaplicar.
- El modelo ya no entra en la huella: `fingerprint_without_model` lo quita antes de
  hashear. `useChat` pasa `workspace.model` a `session.create` (y el multi-run ya lo
  hacía), así dos perfiles con distinto modelo comparten contexto.
- `WorkspaceView` muestra «comparte servidor con …» cuando otro workspace arrancado
  tiene la misma `contextHash`.
- Verificación: `cargo test` 44 en verde (nuevos de migración de store, rutas y lock),
  `cargo clippy -D warnings` limpio, `pnpm check` 618 tests en verde.

## Estado tras perfil por sesión (fase 5)

- Rust: comando `start_profile(workspaceId, profileId)` que congela y materializa
  ese perfil sin tocar el lock por defecto del workspace, arranca su contexto y
  devuelve `ServerInfo` con `model`/`models` del perfil. `stop_workspace` para todos
  los contextos del workspace y desconecta cada contexto del `context.json`.
- Un workspace puede tener varios contextos vivos a la vez (uno por huella). El
  estado (`workspace_status`) sigue devolviendo una entrada por workspace y
  contexto; el frontend las agrupa por `contextHash`.
- Frontend: selector «Perfil del workspace» en la cabecera. Al cambiarlo se llama
  a `start_profile`, se guarda el `ServerInfo` y `Chat` se remonta con el cliente de
  ese contexto. Las claves de sesión, modelo, agente y variante incluyen la huella
  del contexto, así que cada perfil tiene su historial y sus preferencias.
- `ServerInfo.model`/`models` describen el perfil del contexto; las sesiones lo
  reciben al crearse. Si dos perfiles comparten huella (solo cambia el modelo), el
  servidor es el mismo pero cada sesión lleva su modelo.
- Verificación: `cargo test` 45, `cargo clippy -D warnings` limpio, `pnpm check`
  619 tests en verde (nuevo de selector de perfil y de modelo al crear sesión).
- Pendiente: GC de contextos sin uso. El alta rápida y el perfil de cada sesión
  se entregaron después; ver «Estado tras alta rápida de perfiles y perfil de
  sesión».

## Estado tras alta rápida de perfiles y perfil de sesión

- Rust: comando `duplicate_profile(sourceId, manifest)` y helper
  `profiles::copy_profile_dir`. Copia el contenido del perfil de origen
  (`AGENTS.md`, `mcps.json`, `agents/`, `commands/`, `skills/` y `plugins/`), omite
  su manifiesto y guarda el nuevo con el id, nombre y modelo recibidos. El guardado
  normalizado de `save_profile` se comparte vía `persist_profile`; si falla, el
  destino se borra.
- Frontend: `NewProfileDialog` se abre desde el botón «Nuevo perfil» del selector.
  Pide nombre, modelo opcional y ofrecer duplicar el perfil activo. El nombre usa
  `quickProfileId`, así que valida vacío, identificador inválido y colisión. Al
  guardar, `useWorkspaces.profileCreated` hace upsert y ordena la lista, y se
  llama al `start_profile` existente para dejarlo activo sin reiniciar. «Más
  opciones en Ajustes» abre Ajustes → Perfiles; el editor completo no se duplica.
- Perfil de sesión: la metadata `opentemplates.profile` guarda `{ id, name, model }`
  al crear la sesión, tanto desde el chat (`useChatSessions`) como desde la barra
  lateral (`WorkspaceSessions`). `toRawSessionSummaries` conserva la metadata y
  `toSessionSummaries` la lee de forma defensiva; las sesiones antiguas quedan con
  `profile: null` y sin badge.
- UI: la lista de sesiones pinta un badge discreto con el nombre actual del perfil
  (o el guardado si se renombró o borró) y un `title` con nombre, descripción y
  modelo. `App` recuerda el perfil activo por workspace con `onContextChange` para
  etiquetar las altas hechas desde la barra lateral.
- Verificación: `pnpm check` 862 tests en verde, `pnpm build` en verde y
  `cargo test` con 126 tests pasando y 2 ignorados. Tests nuevos de diálogo, alta
  desde el selector, metadata de sesión, badge y copia profunda en Rust.
- Limitaciones: las sesiones de pasos, coordinador y carreras no llevan la
  metadata porque su perfil ya vive en el paso; duplicar no copia locks ni
  contextos vivos, solo el contenido del perfil.

## Estado tras fusionar la ganadora de una carrera

- Rust: `git::merge_worktree(destination, source)` y el comando
  `git_merge_worktree`. Valida que ambos checkouts compartan `git-common-dir`,
  prepara todo en el worktree de la corrida con `git add -A`, obtiene un parche
  binario desde el ancestro común con su rama base (incluye commits que hiciera
  el agente) y lo comprueba en el workspace con `git apply --check`. Si encaja, aplica el parche y prepara en el índice solo
  las rutas tocadas. No crea commits ni ramas. Si no encaja, devuelve `conflict`
  con las rutas afectadas y no escribe nada.
- Resultado `GitMergeResult`: `merged`, `empty` o `conflict`, con ficheros,
  líneas añadidas/borradas, conflictos y mensaje de git.
- Dominio: `Race.merge` pasa de `null` reservado a `RaceMerge` persistido
  (`merged`, `empty`, `conflict`, `failed`). `mergeableWinner` decide si la
  ganadora tiene worktree y no se fusionó ya; `recordMerge` guarda el resultado.
  El parseo antiguo de carreras sin `merge` sigue funcionando.
- Hook: `keepWinner` elige, intenta la fusión y solo limpia las perdedoras si el
  resultado es `merged` o `empty`. En `conflict` o `failed` conserva perdedoras
  y worktrees, muestra el error y ofrece «Reintentar fusión». Sin worktrees no
  intenta fusionar: las corridas compartieron la carpeta y no hay cambios
  atribuibles.
- UI: resumen de la fusión en la cabecera, rutas en conflicto con `role=alert` y
  botón de reintento en la tarjeta de la ganadora. La confirmación explica que
  los cambios quedan preparados sin commit.
- Verificación: `pnpm check` en verde (756 tests), `pnpm build` en verde y
  `cargo test` con 72 tests pasando y 2 ignorados. Tests nuevos de Rust para
  altas/modificaciones/borrados, vacío, conflicto sin tocar el destino y
  rechazo de repos distintos; tests TS de dominio, serialización, hook y vista.
- Limitaciones: no fusiona carreras sin worktrees, no resuelve conflictos ni
  aplica parches parciales, no crea el commit y conserva el worktree y la sesión
  de la ganadora.

## Estado tras sesiones por step

Implementado el lanzamiento y el avance de las sesiones del grafo de features;
el coordinador, la descomposición, la provisión y las carreras se conservan.

- **Perfil y agente por tipo de paso.** `domain/features/steps.ts` centraliza la
  resolución: `coordinate` (coordinador), `recon` (explorador), `plan`
  (planificador), `implement` (implementador), `verify` (verificador) e
  `integrate` (integrador). Manda la elección explícita antes de crear la
  sesión, luego el `profileId` guardado, el perfil cuyo id o nombre coincide con
  el rol, el perfil por defecto y, por último, el primero. El agente se toma de
  `agentId` si existe en el perfil, luego por rol y, si no, el del servidor.
  `coordinatorProfileId` reutiliza el mismo resolutor.
- **Worktree correcto.** `coordinate` e `integrate` usan la raíz de la feature;
  `recon`, `plan`, `implement` y `verify` usan el worktree de su target. El
  scope no cambia el `cwd`: va en el encargo.
- **Runner por paso.** Nuevo comando `start_feature_step_runner(featureId,
  stepId, profileId)` en `feature_runner.rs`. Reutiliza el motor de contextos y
  el dueño `Feature`, así que comparte servidor con el coordinador cuando el
  perfil produce la misma huella y arranca otro cuando no. Cada paso escribe su
  lock en `.runner/steps/<id-saneado>/profile.lock.json`; el coordinador sigue
  con `.runner/profile.lock.json`.
- **Coordinador sin ambigüedad.** Al arrancar el coordinador se guarda
  `.runner/runner.json` con su `contextHash`; `feature_runner_status` filtra por
  ese hash para no devolver el servidor de un paso.
- **Sesión y reanudación.** `LaunchStep` resuelve perfil y agente, crea la
  sesión en el directorio del paso, guarda `sessionId`, `profileId`, `agentId` y
  `contextHash` antes de enviar el encargo y reutiliza la sesión al reabrir. Si
  falla el guardado, intenta borrar la sesión recién creada. El hook bloquea
  lanzamientos duplicados por `stepId`.
- **Grafo y gates.** Solo se lanza un paso pendiente con dependencias `done`.
  `Terminar paso` pasa a `awaiting-review`; `Aprobar y continuar` lo cierra y
  libera a sus dependientes. `plan` y `verify` bloquean implementación e
  integración hasta aprobarse. Al aprobar el último paso la feature queda
  `done`. No hay avance automático al recibir `session.idle`.
- **UI.** `StepSessions` sustituye la lista estática de pasos: muestra perfil,
  agente, sesión y acciones; permite elegir perfil antes de lanzar y abre el
  chat del paso con `StepChat` sobre un workspace sintético. `CoordinatorChat`
  comparte ahora `FeatureSessionChat` con los pasos.
- **Flujo rápido.** `start_feature_step_runner` admite `fast`; el coordinador
  sigue rechazándolo. En `fast` el paso `implement` recibe un encargo sin plan.

Verificación: `pnpm check` en verde (782 tests), `pnpm build` en verde,
`pnpm check:bundle` con 495.61 kB de 500 kB y `cargo test` con 76 tests
pasando y 2 ignorados (incluye pruebas nuevas de rutas y locks de pasos).
`FeatureView` y `FeatureDialog` pasan a chunks perezosos para no engordar el
bundle inicial. También se estabilizó la prueba de preview que reservaba un
puerto libre y podía fallar si otro proceso lo reutilizaba antes del sondeo.
No se levantó la app contra worktrees reales en esta entrega: el flujo de UI se
validó con dobles y el runner con tests puros.

Limitaciones conocidas:

- El avance es manual; falta reaccionar a `session.idle` para pasar a revisión
  automáticamente sin saltarse los gates.
- `stop_feature_runner` para todos los servidores del dueño `Feature`, así que
  parar el coordinador también para los runners de paso vivos. Las sesiones
  quedan guardadas.
- Si cambia el perfil y con él la huella del contexto, la sesión guardada puede
  no existir en el servidor nuevo; se avisa, pero no se reasocia.
- No hay reintento, resolución de conflictos ni reasociación de sesiones
  perdidas.

## Estado tras borrar una feature (worktrees y ramas)

- **Backend**: `feature_delete_preview` calcula el plan sin tocar nada
  (`exists`, `dirty`, `branchExists`, `branchPublished`, `branchInUse` y
  `protectReason`) y `delete_feature(id, forceDirty)` hace la limpieza real.
  Antes de tocar disco para el dueño `Feature` (coordinador y runners de paso) y
  revalida la preview: no confía en lo que vio la UI.
- **Orden**: worktrees de más profundo a menos profundo (los targets están dentro
  del worktree de la raíz), `worktree prune` por repo y después `branch -D`. Solo
  se borra la rama de un worktree que se quitó o que ya no existía.
- **Protecciones**: se conserva la rama base de la entrada, la que existe en
  `refs/remotes/origin/<rama>` o tiene upstream (con `fetch` best-effort antes) y
  la que está checkouteada por un worktree ajeno. Las conservadas se devuelven en
  `keptBranches` con su motivo; no son errores y no bloquean el borrado.
- **Cambios sin commitear**: sin `forceDirty` la limpieza aborta antes de quitar
  nada. La UI muestra la lista de worktrees sucios y exige marcar «Eliminar
  también los cambios sin commitear» para habilitar el botón.
- **Carpeta**: se borra `<appdata>/features/<id>/` (BRIEF, planes, `NOTES.md` y
  `.runner`) solo si coincide exactamente con esa ruta; si no, se conserva y se
  avisa. Nunca se hace `remove_dir_all` sobre una ruta arbitraria.
- **Fallo parcial**: si falla un worktree, una rama o la carpeta, la feature sigue
  en `features.json` con el mismo estado y la UI refresca la preview y muestra
  los errores. Un reintento continúa donde se quedó: worktrees ausentes y ramas
  ya borradas no vuelven a fallar.
- **UI**: el botón «Eliminar» de `FeatureView` abre `DeleteFeatureDialog` desde
  `App.tsx` (lazy). Lista worktrees y ramas, enseña las protegidas, avisa de la
  pérdida de artefactos y del `forceDirty`. No usa `window.confirm` porque el
  puerto `ConfirmDialog` es síncrono y no admite ni listas ni casilla.
- **Verificación**: `pnpm check` en verde (792 tests), `pnpm build` en verde y
  `cargo test` con 86 tests pasando y 2 ignorados; `cargo clippy --all-targets --
  -D warnings` limpio. Tests nuevos de Rust para worktrees anidados, rama base,
  publicada, en uso, sucio sin y con force, idempotencia, fallo parcial con
  reintento y carpeta fuera de `features/`; tests TS de dominio, caso de uso,
  hook y diálogo. No se levantó la app contra worktrees reales: el flujo de UI se
  validó con dobles y la limpieza con repos temporales.
- **Limitaciones**: no se borran ramas remotas, PRs ni sesiones; no se comprueba
  si la rama tiene commits sin integrar (la confirmación avisa de que se
  pierden). La detección de rama publicada usa las refs locales tras un `fetch`
  best-effort: sin red ni refs remotas no puede saber que otra copia la publicó.

## Estado tras detectar candidatos de bootstrap

- **Backend**: nuevo `bootstrap_candidates.rs` con `detect(repo)`. Usa
  `git ls-files --others --ignored --exclude-standard -z` con pathspecs glob
  para `.env*`, `*.local*`, `.npmrc`, `.yarnrc*`, `.tool-versions`, `.nvmrc`,
  `.node-version` y `*.override.{yml,yaml,json,toml}`; excluye `.git`,
  `node_modules`, `dist`, `build`, `.next`, `target`, `coverage`, `out`,
  `.turbo`, `.cache`, logs y `tmp`. Devuelve `BootstrapDetection` con hasta 200
  `BootstrapCandidate { path, kind }`; una lista mayor marca `truncated`.
- **Seguridad**: no se abre ningún candidato: solo se consulta
  `symlink_metadata` para descartar symlinks y entradas que no sean ficheros.
  Las rutas se validan relativas, sin `..`, sin `.git` y sin componentes
  excluidos. Las rutas no UTF-8 se omiten.
- **Comando y puerto**: `detect_bootstrap_candidates(repoId)` resuelve el repo
  registrado y su checkout canónico; no acepta rutas libres. Se expone como
  `FeatureGateway.bootstrapCandidates(repoId)`.
- **Alta**: `useBootstrapCandidates` consulta cada repo seleccionado y
  `FeatureBootstrapSection` agrupa por repo. Lo configurado en `repo.bootstrap`
  aparece marcado y se conserva; lo detectado aparece sin marcar. Aceptar una
  casilla crea `BootstrapEntry` con `mode: copy` y `required: false`. Un fallo
  de detección muestra un aviso y no bloquea el alta.
- **Verificación**: `cargo test` 92 tests pasando y 2 ignorados; `pnpm check`
  en verde (801 tests) y `pnpm build` en verde. Tests nuevos de Rust para
  detección, exclusión de build y dependencias, ficheros rastreados, ausencia de
  contenido, symlinks fuera del repo y truncado; tests TS de propuestas y del
  diálogo.
- **Limitaciones**: no hay edición de rutas arbitrarias en el diálogo (solo
  marcar o desmarcar); la allowlist puede dejar fuera un config no previsto y
  el bootstrap manual sigue siendo la vía para añadirlo. No se levantó la app
  contra repos reales: la UI se validó con dobles y la detección con repos
  temporales.

## Estado tras elegir issues de GitHub en el alta

- **Backend**: nuevo comando `gh_issue_list(projectPath, search, limit)` en
  `gh.rs`. Ejecuta `gh issue list --state open --limit <n> --json
  number,title,labels,author,url,body,state` con el cwd del repo elegido, acota
  el límite a 1..50 (30 por defecto) y recorta la búsqueda a 200 caracteres. El
  parser descarta cualquier issue cuyo `state` no sea `OPEN`, tolera autores
  nulos y etiquetas como objetos o cadenas, y devuelve `GitHubIssue` con número,
  título, etiquetas, autor, URL, cuerpo saneado y marca de recorte.
- **Saneado**: el cuerpo pasa por `issue.rs`: CRLF a LF, fuera caracteres de
  control salvo tabulador y salto de línea, redacción de patrones `ghp_`, `gho_`,
  `ghu_`, `ghs_`, `ghr_` y `github_pat_`, y tope de 4.000 caracteres con marca
  visible. El token de `gh` nunca se lee, se pasa por argumentos ni se registra.
  No existe ningún subcomando de escritura de issues: la app solo lista.
- **Persistencia y artefacto**: `IssueRef` gana `body` opcional y compatible con
  registros antiguos. `save_feature` y el provisioning escriben `ISSUE.md` con
  título, URL, cuerpo y un aviso de que el contenido es dato importado, no
  instrucciones. `artifacts.rs` y `config.rs` comparten `issue::markdown`, así
  que el `ISSUE.md` del workspace o runner también lleva el cuerpo.
- **Puerto y UI**: nuevo `IssueGateway` (`status` y `list`) con adaptador Tauri y
  cableado en el Composition Root. `FeatureIssuePicker` consulta issues del
  metarepo o del primer repo participante, permite cambiar de repo si hay varios,
  busca con debounce de 300 ms y muestra carga, error con reintento y opción
  «Sin issue». Si `gh` falta o no tiene sesión se muestra el motivo y el enlace a
  la documentación, sin bloquear el alta. El issue elegido se guarda en el
  borrador de `FeatureDialog` y no se modifica en GitHub.
- **Verificación**: `cargo test` con 104 tests pasando y 2 ignorados (nuevos de
  parseo, límite, búsqueda, redacción, script `gh` simulado, `ISSUE.md` y
  compatibilidad de `IssueRef`); `pnpm check` en verde (814 tests) y `pnpm build`
  en verde. `pnpm check:bundle` deja el inicial en 497,86 kB de 500 kB (147,14 kB
  gzip), con `FeatureDialog` como chunk perezoso de 28,10 kB. La app no se levantó
  contra un GitHub real: los comandos se validaron con JSON de gh y un script
  falso, y la UI con dobles.
- **Limitaciones**: el cuerpo guardado se recorta a 4.000 caracteres y no se
  conservan etiquetas ni autor en `IssueRef`; `ISSUE.md` se regenera al guardar o
  provisionar y no se edita desde el panel de artefactos; no se listan issues
  cerrados ni se resuelven repos sin remoto de GitHub. El margen del bundle
  inicial es de 2,14 kB, así que la próxima feature pesada debe vigilar
  `pnpm check:bundle`.

## Estado tras selector de elemento en preview (Fase 1)

Rama `feature/preview-selector-elemento` desde `develop`. Plan aprobado en la sesión de trabajo (los planes locales no se versionan).

**Decisión arquitectónica**: proxy propio (opción D de
`docs/preview-viabilidad.md`) sobre el iframe, listener HTTP `127.0.0.1`
efímero sin dependencias nuevas; multiwebview (opción B) descartada
(Wayland + `tauri` `unstable` + relajar IPC remoto). La CSP de la app y
`capabilities/default.json` **no cambian**; contenido remoto sin IPC.

**Implementación**:
- Rust `src-tauri/src/preview_proxy.rs` (nuevo): proxy transparente mínimo
  (loopback-only; upstream fijo validado; sin redirecciones fuera de loopback
  ni a otro origen; rutas saneadas; hop-by-hop; `X-Frame-Options`/
  `frame-ancestors` neutralizados; `Location`/`Set-Cookie` reescritos; CSP
  upstream mínima; **inyección** `preview-selector.js` en `text/html`; token
  de sesión obligatorio; Host check; `__ot__` reservado; `stop`). `preview.rs`
  expone `Target`/`parse_target`/`validate_preview_host`/`connect`/
  `host_header` `pub(crate)`. Comandos `preview_proxy_start` /
  `preview_proxy_stop`; `AppState` `preview_tickets` (`PreviewProxyTicket`,
  un solo uso + TTL, patrón `SessionFileTicket`, sin diálogo nativo nuevo) +
  `preview_proxies`. `src-tauri/src/preview-selector.js` (script inyectado:
  resaltado, captura, selector CSS estable, rol, nombre accesible, texto,
  `getComputedStyle` curado, `postMessage` validado, Escape, no romper
  navegación). Sin dependencias nuevas.
- Dominio `src/domain/preview/element.ts` (nuevo): `PreviewElementContext`,
  `PreviewProxySession`, `sanitizePreviewElement`, `isPreviewSelectorMessage`,
  `PREVIEW_STYLE_PROPS`, límites; `buildPreviewPrompt` añade sección `Elemento`
  numerada recortada; prompt total `PREVIEW_PROMPT_MAX`; payload no confiable.
- `PreviewGateway` += `startElementPicker`/`stopElementPicker`;
  `TauriPreviewGateway`; `tauriCommands` `previewProxyStart`/`previewProxyStop`.
- `PreviewDock.tsx`: botón «Seleccionar elemento» (`aria-pressed`); swap de
  iframe a proxy; `postMessage` validado (origen + `source` + `nonce` +
  esquema); prompt compacto a la sesión activa (`session.prompt`); Escape sale
  y restaura; para proxy al salir/desmontar; sin sesión avisa. Fase 1 **sin
  screenshot** y **sin consola**; **sin HMR/WS** por el proxy.

**Verificación**: `cargo test preview_proxy` + `cargo test preview`;
`cargo test` total (flaky `gh` `Text file busy` reintentado); `pnpm check`
(typecheck + lint + format + `check:layers` + tests; **829** TS); `pnpm build`.
Tests nuevos Rust (token, anti-rebinding, ruta, no-arbitrario, redirección,
inyección, `Location`, cookie, CSP, real local) + `element.test.ts` +
`PreviewDock.test.tsx`. CSP/capabilities sin cambios. **No** verificado a mano
en app Tauri real/Wayland (sin entorno gráfico); pasos en `docs/seguridad.md`.
**No commiteado ni publicado.**

**Docs**: `docs/seguridad.md` («Proxy del preview y selector de elemento»),
`docs/preview-viabilidad.md` (decisión 4 / opción D),
`docs/estado-plan-paridad.md` (punto 3 + decisiones), `docs/handoff.md`.

**Pendiente Fase 2** (no autorizada): screenshot del elemento, consola del
preview, HMR/WebSocket por el proxy.

## Estado tras archivar sesiones

- **Objetivo**: archivar y desarchivar sesiones desde el listado, sin borrar
  nada. No se commitea ni se publica; rama `feature/archivar-sesiones` desde
  `develop`.
- **SDK** `@opencode/client` 2.3.2 verificado en
  `node_modules/@opencode/client/dist/promise/generated/types.d.ts`:
  `session.update` `SessionUpdateInput.archived?: boolean`
  (`session.update({ sessionID, archived: true|false })`, `title` opcional,
  output `void`); `session.list` `SessionListInput.archived?: boolean`
  (`session.list({ archived })`, `archived` por defecto excluye archivadas);
  eventos `session.archived` y `session.unarchived` (`data.sessionID`);
  `SessionInfo.time.archived?: number`. El adaptador reenviaba `input` tal cual;
  el puerto era más estrecho.
- **Dominio** `src/domain/chat/sessions.ts`: `SessionSummary.archived`;
  `RawSessionSummary.archived?` + `time.archived?`; `toSessionSummaries` marca
  `archived`; `eventTouchesSessionList` añade `session.unarchived`
  (`session.archived` ya estaba). Sin SDK.
- **Puerto** `src/domain/repositories/ChatGateway.ts`:
  `session.list({ ..., archived? })`; `session.update({ sessionID, title?,
  archived? })` (en `ChatGateway` y `ChatServer`).
- **Datos** `src/data/OpencodeChatGateway.ts` reenvía `archived`;
  `src/data/opencodePayloads.ts` `toRawSessionSummaries` conserva `archived`.
- **Hook** `src/presentation/hooks/useChatSessions.ts`: `archivedView` /
  `setArchivedView`; `refreshSessions` pide `archived: archivedView`;
  `archiveSession(id)` / `unarchiveSession(id)` (`session.update`; actualización
  inmediata del estado local + `refreshSessions`; errores a `sessionsError`);
  reexportado por `useChat`. **No se archiva la sesión activa**: `archiveSession`
  no actúa si `id === sessionId`. Los eventos `session.archived` /
  `session.unarchived` refrescan vía `eventTouchesSessionList` (el consumidor
  `useChat` ya se suscribe).
- **Componente** `src/presentation/components/WorkspaceSessions.tsx`:
  `archivedView` local; toggle «Ver sesiones archivadas» / «Ver sesiones
  activas» (`aria-pressed`); botón «Archivar» por sesión no activa con
  confirmación `root.confirm` («¿Archivar la sesión «X»? Podrás restaurarla
  desde «Archivadas».»); botón deshabilitado en la sesión activa; en modo
  archivadas botón «Restaurar» y no se muestran importar/nueva; `session.list`
  con `archived`; inmediata + `refreshSessions`; estado vacío «No hay sesiones
  archivadas.»; copia en español. La sesión activa no se cierra ni se cambia
  automáticamente.
- **Sesión activa (decisión)**: se bloquea archivar la sesión activa (no se
  cierra ni se cambia de sesión automáticamente); el usuario cambia de sesión y
  archiva la otra. No se archiva la activa aunque llegue un evento externo
  (fuera de alcance); solo se refresca la lista.
- **Confirmación**: sí para archivar; no para restaurar; borrar sigue igual.
- **Tests**: extendidos `src/domain/__tests__/sessions.test.ts`,
  `src/tests/opencodePayloads.test.ts`,
  `src/presentation/hooks/__tests__/useChatSessions.test.tsx`,
  `src/presentation/components/__tests__/WorkspaceSessions.test.tsx`, y
  `useChatTransfer.test.tsx`; fake `src/tests/fakes.ts` (`session.list` filtra
  por `archived`, `session.update` aplica `archived`/`title`).
- **Docs**: nota en «Historial de sesiones»; `docs/estado-plan-paridad.md`
  «Qué queda» sin entregas mergeadas ni «Archivar sesiones».
- **Puerta de cierre**: `pnpm check`, `pnpm build`, `cargo test` en
  `src-tauri`. **No commiteado ni publicado.**
- Plan local de la sesión (no versionado).

## Estado tras reparar workspaces `missing`

- **Qué**: un workspace `mode == worktree` cuya carpeta ya no existe (estado
  `missing`, `worktree_status.exists == false`, `workspace.missing`) se repara
  recreando su worktree desde el estado guardado. `docs/estado-plan-paridad.md`
  punto 1 de «Qué queda» saldado.
- **Comando Rust**: `repair_workspace(id) -> Result<ConfigOutcome, String>`
  (`src-tauri/src/commands.rs`, registrado en `lib.rs`; núcleo
  `repair_workspace_inner`, testeable sin `State`). Reutiliza `repoId`, ruta
  (`worktreePath`, o `projectPath` si no hay `worktreePath`) y `branch`
  guardados; perfil/lock no se re-aplica.
- **Semántica git** (reutiliza `git::worktree_add`, `git::worktree_remove`,
  `git::branch_in_use`, `git::local_branch_exists`, `git::ref_exists` nuevo,
  `git::main_branch`, `git::remote_*`):
  - Rama local `branch` existe: `git worktree add <ruta> <branch>` (montar
    sobre ella; sin `-B`, `--force` ni reset; no se mueve la rama).
  - Rama local ausente: `git worktree add -b <branch> <ruta> <base>`; `base` =
    `baseBranch` guardada si verifica (`git rev-parse --verify`), si no
    `origin/<main>` (si hay remoto) o `<main>` (`repo.main_branch`, con
    recomputación `git::main_branch`), igual que `create_workspace`. `base`
    deja de descartarse al crear worktrees: nuevo campo
    `Workspace.base_branch` / `baseBranch`, `#[serde(default)]` / `?`, relleno
    en `create_workspace` con la base real; retrocompatible con
    `workspaces.json` antiguo.
  - **Nunca se toca una carpeta existente con contenido**: si la ruta destino
    existe, error claro sin tocarla. **No se borra nada**: ni `git worktree
    remove` sobre el destino, ni `git branch -D`, ni borrado de carpetas. Única
    excepción interna: si la ruta no existe y quedó registrada en
    `.git/worktrees/*`, limpiar solo esa entrada obsoleta con
    `git worktree remove <ruta>` sin `--force`, ignorando error (necesario tras
    `rm -rf`/`mv`; verificado). No `git worktree prune` global.
  - **No repara `adhoc` ni `principal`.**
  - Errores claros: ruta ocupada; repo no existe (sin `repoId`, registro
    ausente, carpeta ausente en disco, o no es repo git); falta la rama (rama
    guardada vacía, o sin base guardada ni rama principal para recrearla); rama
    ya checked out en otro worktree; error git de `worktree add`.
  - **Estado al terminar**: re-materializa contexto
    (`materialize_workspace`/`materialize_and_remember`); `projectPath` y
    `worktreePath` al destino, `missing=false`, `updatedAt`, `contextHash`
    (`context_hash`, vía `remember_context`); `state.save()`. No re-para ni
    re-arranca servidor opencode. (`missing` es `#[serde(skip)]`, se recalcula
    en `bootstrap`.) Si `materialize` falla tras recrear el worktree, se
    devuelve error sin borrar nada ni persistir `contextHash`; reintento seguro.
- **Frontend** (Clean Architecture): `WorkspaceGateway.repair(id)`; `api.repairWorkspace`;
  `TauriWorkspaceGateway.repair`; `Workspace.baseBranch`; nuevo caso de uso
  `RepairWorkspace` (`src/domain/usecases/RepairWorkspace.ts`): solo `worktree`,
  confirmación por puerto `ConfirmDialog`, mensaje que explica qué se recrea
  (worktree en la ruta, rama, recreación desde base guardada/rama principal,
  **no se borra nada**, carpeta con contenido no se toca), rechazado no llama;
  `CompositionRoot.provideRepairWorkspace`. `useWorkspaces.repair(id)`:
  confirma, repara, `refresh()`, aviso `notice`, errores como aviso. **No**
  `window.confirm` en `presentation`. `WorkspaceView`: prop `onRepair`, botón
  **«Reparar»** en el aviso `workspace.missing`, solo si `mode === "worktree"`
  (sustituye la sugerencia manual de `git worktree add`); `App` cablea
  `onRepair`. La confirmación es nativa `window.confirm` vía `ConfirmDialog`.
- **Tests**: Rust `commands::tests` `repair_worktree_*` (repo git real temp,
  sin opencode): **ruta ocupada** (no toca contenido, no crea rama), **rama
  existente** (monta, no mueve rama, no resetea, no toca principal, persiste
  `contextHash`, `worktreePath`, `projectPath`, `missing=false`), **rama
  ausente** (recrea desde rama principal y desde `baseBranch`), entrada
  `.git/worktree` obsoleta (no borra rama), rechaza `adhoc`/`principal`, repo
  no existe (registro + disco), falta la rama. `git::ref_exists`. TS vitest:
  `src/domain/__tests__/RepairWorkspace.test.ts`,
  `src/presentation/hooks/__tests__/useWorkspaces.test.tsx` (nuevo),
  `src/presentation/components/__tests__/WorkspaceView.test.tsx`, ajustes
  `fakeGateway`/`makeWorkspace`.
- **Presupuesto de bundle**: la acción añadía ~1.3 kB al chunk inicial y
  superaba los 500 kB (`develop` ya estaba al 99.76%). Se sube
  `DEFAULT_BUDGET_KB` a 510 kB en `scripts/check-bundle-budget.mjs` con margen
  para features cortas; el código que no haga falta al arrancar debe ir a un
  chunk lazy antes de seguir subiéndolo (`WorkspaceView`, hoy inicial, es el
  candidato natural). Inicial actual: 499.94 kB.
- **Puerta de cierre**: `pnpm check`, `pnpm build`, `cargo test` en `src-tauri`
  (+ `cargo fmt`, `clippy`). Entregado en la rama
  `feature/reparar-workspaces-missing`, PR #122.
- Plan local de la sesión (no versionado).

## Estado tras GC de contextos

- **Qué**: recolección **manual** de contextos de opencode que ya no usa ningún
  workspace, desde Ajustes → Sistema → Contextos. La vista previa no toca nada; el
  borrado solo ocurre tras confirmación explícita. No hay GC automático.
- **Candidato** (`src-tauri/src/context_gc.rs`): contexto de
  `<appdata>/contexts/<huella>/` si (1) ningún id de su `context.json.workspaces`
  existe en `workspaces.json` ni en `features.json`, (2) ningún workspace guardado
  tiene ese `contextHash` y (3) no hay servidor vivo en `state.servers`. Las features
  cuentan como dueñas porque el runner las engancha al mismo `context.json`.
- **Comandos Rust** (registrados en `lib.rs`):
  - `context_candidates(state) -> Vec<ContextCandidate>`: hash, `root` opcional,
    `sizeBytes` (recursivo sin seguir symlinks), `updatedAt` y `staleWorkspaces`.
    Sin efectos secundarios.
  - `delete_contexts(state, hashes) -> ContextGcOutcome`: por cada huella valida que
    sea un único componente dentro de `contexts/` (rechaza `/`, `..`, `.`), revalida
    referencias bajo lock, para un servidor **huérfano** (vivo y sin dueños) antes de
    borrar y **bloquea** un servidor con dueños. Devuelve `deleted`, `skipped` con
    motivo, `errors` y `freedBytes`; un fallo no aborta las demás.
- **Frontend** (Clean Architecture): `ContextsGateway` (candidatos y borrado),
  `TauriContextsGateway`, caso de uso `CleanupContexts` (confirmación por
  `ConfirmDialog` con recuento y tamaño; cancelar no llama al gateway),
  `provideCleanupContexts()` en el CompositionRoot y `ContextsSection` en el chunk
  lazy de Ajustes. Todos los candidatos vienen marcados; el usuario puede desmarcar,
  ve el total y tras borrar la lista se recarga con el espacio liberado y los motivos
  omitidos. Estado vacío: «No hay contextos huérfanos».
- **Tests**: Rust `context_gc::tests` con directorios temporales para contexto
  referenciado (no candidato ni borrable, también por `contextHash`), huérfano
  (candidato, `freedBytes > 0`, carpeta eliminada), servidor vivo activo (bloqueado)
  y huérfano (se para y luego se borra), más huellas con ruta rechazadas. TS
  `src/domain/__tests__/CleanupContexts.test.ts` y extensión de
  `SettingsLibrarySections.test.tsx` (lista, confirmación, cancelación y recarga).
- **Docs**: `docs/estado-plan-paridad.md` y `docs/modelo-templates-repos.md`
  actualizados; la suspensión de contextos inactivos sigue pendiente.
- **Puerta de cierre**: `pnpm check`, `pnpm build`, `cargo test` en `src-tauri`.
  Entregado en la rama `feature/gc-contextos`, PR #124.
- Plan local de la sesión (no versionado).

## Estado tras pill de todos del agente

- **Objetivo**: activar por workspace la herramienta experimental `todowrite` de
  opencode y mostrar en el chat el progreso de los todos del agente con una lista
  expandible. Apagado por defecto; sin el flag, el chat se comporta igual.
- **Herramienta del servidor** (schema de `@opencode/schema` y binario local
  opencode v2.4.2): el flag `experimental.todo` registra la herramienta
  `todowrite` solo si está activo. Su entrada es
  `{ todos: [{ content: string, status: "pending" | "in_progress" | "completed" |
  "cancelled" }] }` y la salida repite la lista. Con el flag apagado no hay partes
  `todowrite`.
- **Persistencia y config**: nuevo campo `Workspace.experimental_todo` /
  `experimentalTodo` con `serde(default)` y `false` por defecto. El comando
  `update_workspace` lo guarda y `config::render_config` escribe
  `experimental.todo: true` solo cuando está activo, fusionándolo con el resto de
  claves `experimental` de la config global. Con el flag apagado no se añade la
  clave: los workspaces existentes conservan su config y su huella. Ajustes →
  Workspace → Experimental tiene el interruptor y el aviso de función
  experimental.
- **Reconstrucción fiable**: sí es fiable, pero no basta con
  `session.tool.called`, que trae `id` e `input` pero no el nombre de la
  herramienta. El nombre llega en `session.tool.input.started` (`id` + `name`), y
  la confirmación en `session.tool.success`. El reducer correlaciona por `id`,
  guarda la entrada de `called` como pendiente y solo publica la lista con
  `success`. El historial persistido trae la parte completa
  (`content[].name === "todowrite"` y `state.input.todos`), así que la recarga
  incremental al cerrar turno corrige eventos perdidos y cubre turnos anteriores.
  No hay polling ni peticiones nuevas.
- **Dominio**: `src/domain/chat/todos.ts` (`TodoStatus`, `AgentTodo`,
  `toAgentTodos`, `latestTodoList`, `todoProgress`). `ToolActivity` adjunta
  `todos` solo en `todowrite` completado; `ChatStreamState` añade `todos`,
  `todoToolNames` y `pendingTodos`. `useChat` expone `todos` (stream en vivo o
  última lista del historial).
- **UI**: `TodoPill` en la barra del composer, junto al chip de objetivo, solo si
  `workspace.experimentalTodo` y la lista no está vacía. Muestra
  `completados/total`, resumen por estado y lista expandible con estados. Estilos
  en `styles.css`; sin dependencias nuevas.
- **Límite conocido**: activar el flag altera la huella del contexto, así que el
  servidor en marcha sigue con la config anterior y las sesiones del contexto
  anterior no aparecen en la vista nueva (siguen en su contexto; desactivar el flag
  vuelve a la huella original). El aviso de Ajustes lo explica y pide reiniciar el
  workspace; no se para ni se reinicia automáticamente para no cortar sesiones,
  PTYs ni permisos. Es el mismo comportamiento que otros cambios de config del
  contexto (skills o perfil), no una regresión de este flag.
- **Tests**: nueva `src/domain/__tests__/chatTodos.test.ts`; extensiones de
  `chatMessages.test.ts`, `chatStream.test.ts`, `Chat.test.tsx`,
  `TodoPill.test.tsx` (nueva), `useWorkspaceSettingsForm.test.tsx`,
  `SettingsDialog.test.tsx`, `usecases.test.ts` y `config::tests` de Rust. El caso
  clave del reducer es `input.started` → `called` → `success`; un `failed` o la
  falta del nombre no publican nada.
- **Presupuesto de bundle**: el inicial queda en 513.55 kB. Se sube
  `DEFAULT_BUDGET_KB` de 510 a 515 kB en `scripts/check-bundle-budget.mjs` con
  margen para esta entrega; antes de seguir subiéndolo, `WorkspaceView` (hoy
  inicial) es el candidato natural a chunk lazy.
- **Puerta de cierre**: `pnpm check`, `pnpm build`, `cargo test` en `src-tauri`,
  más `pnpm check:bundle`. Entregado en la rama `feature/pill-todos`, PR #126,
  mergeado en `develop` (`a104bf0`); pendiente de verificación manual
  (V-TODO-01).
- Plan local de la sesión (no versionado).

## Estado tras verificación de paridad

Rama `chore/verificacion-paridad` (desde `origin/develop` `a104bf0`), mergeada en
`develop` como PR #127 (`840b35b`). Sin GUI verificada ni credenciales GitHub
reales; la verificación manual quedó en el checklist.

**Paridad funcional cerrada**: no queda ninguna entrega pendiente de la lista
inicial. Estado real y detalle en `docs/estado-plan-paridad.md`. Verificación
manual **no** ejecutada aquí: checklist reproducible nuevo en
**`docs/verificacion-manual-paridad.md`** con precondiciones, pasos exactos,
resultado esperado y registro; escenarios **V-WAY-00/V-WAY-01** (app abre +
preview Wayland con terminal/dock + CSP), **V-SEL-01** (selector de elemento),
**V-GH-01** (issues `gh` real), **V-GH-02** (PR real; requiere permiso
explícito), **V-FEAT-01** (flujo completo de feature con worktrees: issue →
bootstrap → provisión → coordinador → steps → borrado), **V-RACE-01** (carrera
con fusión de ganadora), **V-ARCH-01** (archivar/desarchivar), **V-PROF-01**
(perfiles), **V-KEY-01** (atajos), **V-GC-01** (GC de contextos) y extra
**V-TODO-01** (pill de todos). Pasos manuales de CSP también en
`docs/seguridad.md`. `docs/releases.md` sin cambios.

### Verificado aquí (ejecutado, 2026-11-29)

- `pnpm install --frozen-lockfile` OK (instala `rollup-plugin-visualizer`
  6.0.11; spec `^6.0.11` == lock).
- `pnpm check`: capas (159 ficheros), typecheck, lint, formato, **913 tests /
  95** ficheros.
- `pnpm build`: OK (tras `pnpm install`; antes un `UNRESOLVED_IMPORT`
  `rollup-plugin-visualizer` por no estar instalado, no por código). Chunk
  principal 500,38 kB + aviso informativo; no error.
- `pnpm check:bundle`: **513,65 kB / 515 kB**.
- `cargo test` (`src-tauri`): **131 pasan, 2 ignorados**.
- `cargo clippy --all-targets -- -D warnings`: **limpio** (tras los arreglos).
- `pnpm tauri dev`: **compila** (`opentemplates v0.2.2`) + Vite `localhost:1420`
  + `opencode` v2.4.2; llega a `Running target/debug/opentemplates`. **No abre
  ventana en este entorno** (no es fallo de app): Wayland → `GLib-GIO-ERROR`
  `Settings schema 'org.gnome.settings-daemon.plugins.xsettings' does not
  contain a key named 'antialiasing'`; `GDK_BACKEND=x11` → `snap/core20`
  `libpthread.so.0: undefined symbol: __libc_pthread_init`. Coincide con
  `docs/seguridad.md` §«Pendiente» («en esta máquina no se abre la ventana»).
  Verificación de ventana/CSP/Wayland/IPC = checklist V-WAY-*. `GSETTINGS_*`
  no lo salva; es del host. CSP no verificable en CI.
- `gh` v2.106.0; `gh auth status` sesión; **solo lectura** (`gh issue list`
  `[]`); remote `git@github.com:RoberPombo/OpenTemplates.git`. **No** se creó
  issue/PR, no push, no publicar. `docs/seguridad.md` §«Pendiente» CSP GUI
  sigue pendiente de arranque manual.

### Fallos reproducibles corregidos en esta rama

Pre-existentes en `origin/develop`, sin relación con otras features; mínimos:

- `src-tauri/src/preview_proxy.rs`: `const SOURCE_NAME` **no usada** (el nombre
  de origen `opentemplates-preview-selector` vive en `preview-selector.js` y
  `src/domain/preview/element.ts`; el test usa el literal). **Eliminada**.
- `src-tauri/src/preview_proxy.rs` `rewrite_location`:
  `if !validate_preview_host(...).is_ok()` → `if validate_preview_host(...)
  .is_err()` (clippy `nonminimal_bool`). Sin cambio de comportamiento.

- `src-tauri/src/profiles.rs` `copy_dir_contents`: reformat `cargo fmt`
  (`fs::read_dir(...)` + `map_err`); sin cambio de comportamiento. Pre-existente.

Puerta tras arreglo: `cargo test` 131 + `cargo clippy -D warnings` limpio +
`cargo fmt --check` limpio. `pnpm check`/`pnpm build` sin tocar TS. Ningún
cambio grande; no se propone plan extra. (El `UNRESOLVED_IMPORT` de `rollup-plugin-visualizer` se resolvió
instalando deps con `--frozen-lockfile`, no editando código.)

### Qué queda

- Ejecutar el checklist manual con usuario en sesión gráfica real (Wayland
  para V-WAY-01, sin forzar X11), `opencode` real, `gh auth` real y repo
  desechable; **PR real y escritura GitHub solo con permiso explícito**; no
  contar como verificado lo no ejecutado.
- Entorno host aquí impide abrir ventana (GLib schema / snap); no es fallo de
  app. CSP app + `capabilities/` sin cambios; sin preview remoto; Fase 2
  preview (screenshot/consola/HMR-WS) no autorizada; GC sin automático;
  suspensión de contextos inactivos pendiente; avance de steps manual; `docs/
  seguridad.md` items «Pendiente o limitado por el plan»/«Depende de una
  persona» (tokens, claves, Dependabot, GHAS) sin cambios.
- `docs/estado-plan-paridad.md` actualizado (paridad cerrada + estado real de
  verificación); `docs/releases.md`/`docs/seguridad.md` sin cambios.
- La verificación en sí no commitea; **commits y push solo con permiso
  explícito** del usuario. Convención: commits en español con prefijo
  convencional.

## Estado tras auditoría de seguridad y dependencias (2026-11-29)

PR #128, mergeado en `develop` (`77e85e0`) desde `chore/auditoria-seguridad`.
**Sin release.** Informe: **`docs/auditoria-seguridad-2026-11-29.md`**. CSP, `capabilities/`,
`docs/seguridad.md`, `SECURITY.md`, `docs/releases.md` sin cambios de permisos.

### Primera entrega (commits e8754b8 + 6eaad5a)

Auditoría completa con `cargo tree -i glib`, `cargo audit`, `pnpm audit`, `gh api` de Dependabot (lectura OK;
token sin `security_events`), versiones Tauri/wry/plugins y `pnpm outdated`. Revisados CSP, capabilities y el flujo
tickets/loopback del preview y el terminal. Primera tanda de 20 parches Rust in-range en `Cargo.lock`.

### Bump de Tauri 2.13.0 (segunda tanda, mismo 2026-11-29)

- Toolchain: `rustup update stable` → `rustc 1.100.1` (antes 1.90.0).
- **`tauri 2.13.0`**: `gtk 0.19.0`, `glib 0.22.11`, `wry 0.58.2`, `tao 0.38.0`, `muda 0.22.0`,
  `webkit2gtk 3.0.0`, `tauri-build/codegen/macros 2.8.0`, `tauri-plugin 2.8.0`; plugins dialog/fs/notification/
  process/updater alineados. **Cierra GHSA-wrw7-89jp-8q8g / RUSTSEC-2024-0429** (`glib >= 0.20`).
- **Bloqueo resuelto:** `tauri-plugin-dialog 2.8.4` (rfd 0.17 `gtk3`) chocaba con `gtk-sys 0.19`
  (`links = "gtk-3"`). Se pasa a `default-features = false, features = ["xdg-portal"]`: en Linux los diálogos
  usan **`xdg-desktop-portal`** (requisito de runtime: portal + backend GNOME/KDE), sin enlazar GTK3. Windows/macOS
  sin cambio. **Pendiente verificación GUI de los diálogos y de CSP.**
- **npm seguro aplicado:** `@tauri-apps/api`/`cli` 2.13.0, `@types/react` 19.3.3, `vitest`/`coverage` 5.1.2,
  `oxlint` 1.95.0, `oxfmt` 0.80.0, `vite` 8.4.0. `pnpm audit` 0. `@opencode/client` 2.4.2 **no**: bundle
  512.55 → 515.31 kB (> 515). `rollup-plugin-visualizer` 7 major y `sha2` 0.11 major: no.
- **Ajustes clippy Rust 1.100** (sin cambio de comportamiento): `values_mut()`, `sort_by_key`, `while let`.
- `cargo audit` tras el bump: **0 vulnerabilidades**; quedan 4 *unmaintained* (`chrono`, `zbus_names`, `zvariant`,
  `zvariant_derive`) sin fix. `glib` y `proc-macro-error` ya no aparecen.

### Gate (verde, ejecutada aquí)

`pnpm check` 913/913; `pnpm build` OK; `pnpm check:bundle` **512.55 kB / 515**; `cargo build --locked` OK;
`cargo test --locked` **131 passed, 2 ignored**; `cargo clippy --all-targets --locked -- -D warnings` limpio;
`cargo audit` 0 vulns; `pnpm audit` 0.

### No verificado aquí

CSP/`connect-src`/preview remoto/capabilities y **diálogos `xdg-portal`** no verificados GUI (sandbox no abre
ventana); verificación manual `docs/seguridad.md` + `docs/verificacion-manual-paridad.md`. `docs/seguridad.md`
pendientes preexistentes intactos. Convención: commits en español con prefijo convencional.

## Mantenimiento de dependencias (2026-11-29)

Rama `chore/mantenimiento-dependencias` desde `origin/develop` `21f39c9`. **Sin commitear ni publicar.** Informe:
[`auditoria-seguridad-2026-11-29.md`](auditoria-seguridad-2026-11-29.md) §«Actualización 2026-11-29: mantenimiento
de dependencias».

- **Dependabot:** 0 alertas abiertas (la de `glib` quedó `fixed`) y 0 PRs del bot; code scanning 0.
- **`@opencode/client 2.3.2 → 2.4.2` aplicado.** Delta real +2.76 kB (512.55 → 515.31 kB, 0.31 sobre el tope).
  Absorbido con `WorkspaceView` en `lazy()` + `Suspense` (chunk de 107.70 kB): bundle inicial **409.53 kB
  (120.02 kB gzip) / 515**. `connectToken` sin cambios de tipo; cliente y servidor opencode v2.4.2. Un test de
  `App` pasa a `findByText` porque la vista resuelve en un chunk.
- **`sha2 0.11.2` aplicado (2026-11-30, major aprobado):** `sha2 = "0.11"`; Cargo resuelve la `0.11.2` que ya
  entraba por `tauri-codegen` y desaparece la copia `0.10.9` con `digest 0.10`/`crypto-common`/`generic-array`. Sin
  cambios de código; el hex de la huella no cambia.
- **`rollup-plugin-visualizer 7.3.0` aplicado (2026-11-30, major aprobado):** `pnpm analyze` funciona con Vite 8;
  fijado exacto (`7.3.0`), con lo que npm queda **100% exact-pinned** (desaparece la excepción `^6.0.11`).
- **GitHub Actions:** todas en su última release. `github/codeql-action` v4.39.5 (2026-11-24) espera el cooldown
  de 7 días (2026-12-01); no se adelanta.
- **Cargo:** `generic-array 0.14.7` y `target-lexicon 0.13.5` retenidos por pins exactos de `crypto-common 0.1.7`
  y `cfg-expr 0.20.11`; sin acción. Siguen los 4 `unmaintained` sin fix.
- **Gate:** `pnpm check` 913/913; `pnpm build` OK; `pnpm check:bundle` 409.53 kB / 515; `pnpm install
  --frozen-lockfile` OK; `cargo test` 131 passed / 2 ignored; clippy `-D warnings` limpio; `cargo audit`
  0 vulnerabilidades; `pnpm audit` 0; `pnpm analyze` correcto con `rollup-plugin-visualizer` 7.3.0.

PR #130 (`chore/mantenimiento-dependencias`): `chore(deps): actualizar @opencode/client a 2.4.2 y trocear
WorkspaceView`, `docs: registrar el mantenimiento de dependencias` y `chore(deps): aplicar los majors sha2 0.11 y
rollup-plugin-visualizer 7`.

## Verificación manual de paridad (2026-12-02)

Rama `chore/ejecutar-verificacion` (desde `7ecf526`), mergeada en `develop` como PR #131 (`f1c32b5`). Ejecutada en
Linux/Wayland con app 0.2.2 en dev y `opencode` 2.4.2: **todos los escenarios del checklist en PASS**
(V-WAY-00/01, V-SEL-01, V-GH-01/02, V-FEAT-01, V-RACE-01, V-ARCH-01, V-PROF-01, V-KEY-01, V-GC-01 y V-TODO-01),
incluida una PR real y una feature end-to-end en un repo desechable. Las incidencias aparecidas se corrigieron en la
misma PR: tecla física `Backquote`, token del proxy en la ruta sin fuga al prompt, `window.confirm` asíncrono, push
con upstream heredado, reconciliación de la carrera y variante `primary` del botón de ganadora.

Gate: `pnpm check` 919 tests en 95 ficheros; `pnpm build`; `pnpm check:bundle` 409,68 kB / 515 kB; `cargo test
--locked` 133 pasan + 2 ignorados; clippy limpio. Detalle y evidencia por escenario en
`docs/verificacion-manual-paridad.md`. Queda pendiente borrar el repo desechable de GitHub (el token no tiene
`delete_repo`).

## UI: modales, paneles, tipografía y Arena (2026-12-03)

Rama `feature/ui-modales-arena` desde `origin/develop` `fc72475`. PR
[#134](https://github.com/RoberPombo/OpenTemplates/pull/134). Sin release.

- **Modales unificados** sobre Base UI Dialog (`presentation/components/ui/Modal.tsx`): centrado real,
  foco atrapado, Escape, clic fuera y mismo pie en todos los diálogos. Las confirmaciones del puerto
  `ConfirmDialog` se pintan con `AppConfirmDialog` + `ConfirmHost`; ya no se usa `window.confirm`. El modal
  de confirmación y los diálogos pesados se cargan bajo demanda.
- **Riel derecho del workspace** (`DockRail`): Resumen, Cambios, Ficheros, Terminal y Vista. Un único panel
  abierto a la izquierda del riel; terminal y vista dejan de ocupar la parte inferior. La terminal se
  autoinicia al abrir el dock si no hay ninguna viva.
- **Menú contextual del workspace** con clic derecho: Abrir, Arrancar/Reanudar/Parar, Reparar worktree y
  Eliminar. Se retiraron de la cabecera el botón Parar y la × de eliminar. El menú nativo del webview
  («Inspeccionar elemento») queda desactivado.
- **Apariencia → Densidad y tipografía**: familia de interfaz y código, escala de interfaz y chat, grosor,
  tamaño del terminal y del código. Se aplica al momento; xterm actualiza sin recrear la pestaña. Los
  tamaños del CSS pasan a `rem` para que la escala sea real.
- **Ajustes → Comandos**: catálogo de la paleta con sus atajos y acceso a la paleta. Parar y Eliminar
  workspace entran en el catálogo y sus atajos se asignan desde Atajos. El botón Comandos sale del pie de
  la barra lateral.
- **Carrera pasa a Arena** y su entrada se monta en el pie de la barra lateral, encima de Ajustes. Se
  actualizan títulos, botones, avisos y el grupo del catálogo; los identificadores internos se conservan.

Gate: `pnpm check` 945 tests; `pnpm build` OK; `pnpm check:bundle` 397.56 kB / 515 kB; `cargo test
--locked` 147 pasan + 3 ignorados. Verificación visual del modal, del riel y de los controles de tipografía
con Chrome (escala 115 % y chat 125 %).

## Contexto por worktree y roles con recorte por agente (2026-12-06)

Rama `feature/contexto-por-worktree` desde `origin/develop` `efa2149`. PR
[#135](https://github.com/RoberPombo/OpenTemplates/pull/135). Sin release.

- **Un contexto y un servidor por worktree**, también en features: la raíz y cada
  target tienen su base; los pasos del mismo target comparten contexto, lock y
  servidor. Cambiar de rol ya no abre otro servidor.
- La **base del worktree** (MCPs, skills, plugins e instrucciones) se congela en
  `profile.lock.json`; `start_profile` solo suma agentes, comandos y filtros del
  rol. Reaplicar actualiza la base y conserva instrucciones y roles.
- **Recorte por agente** (`agentFilters`): reglas `deny` de skill y `<server>_*`
  en la config del contexto. El MCP sigue conectado, pero el modelo del rol no ve
  sus tools. El panel derecho muestra lo que ve el agente y permite activarlo u
  ocultarlo; la UI de recorte vive en Perfiles → «Qué ve cada agente».
- **Instrucciones del worktree** en Ajustes → Perfil y **capa común de la
  feature** en su vista, aplicada a todos sus targets; se pintan en el AGENTS.md
  combinado. Un worktree sin capa propia adopta la del perfil al arrancar.
- La **huella usa la carpeta del worktree**; al cambiar se copia la DB del
  contexto anterior, así que las sesiones no se pierden. Las bases por paso pasan
  a bases por target.
- `@opencode/client` sube a **2.4.5**.

Gate: `pnpm check` 946 tests, `pnpm build`, `cargo test` 152 pasan + 3 ignorados y
`clippy` limpio. Verificados en la app el recorte por agente y la migración de la
DB; la capa de instrucciones y la feature de prueba quedan para la comprobación
manual.

## Perfiles por repositorio y subperfiles por target (2026-12-06)

Rama `feature/perfiles-repo` desde `origin/develop` `defcf4b` (PR #135 ya
mergeado). Sin release.

- **Perfil del repo**: `Repo.profileId` apunta al perfil que fija el catálogo
  (MCPs, skills, plugins), la capa AGENTS.md y los agentes de todos los worktrees
  del repo. Guardar el perfil incrementa su revisión (`version`).
- **Subperfil por target**: `FeatureTarget.subprofileId` y `subprofiles.json`.
  Solo añade su capa AGENTS.md; no toca el catálogo.
- **Base efectiva**: catálogo del perfil del repo + AGENTS.md del repo +
  AGENTS.md del subperfil + instrucciones del worktree/feature. La revisión y el
  subperfil congelados viven en `profile.lock.json`.
- **Actualización explícita**: los worktrees activos ofrecen «Actualizar ahora»
  (contexto nuevo, copia de DB y reinicio de su servidor); los inactivos quedan
  pendientes y avisan al abrirse. No hay reaplicación en masa.
- **Migración**: el perfil del repo se toma del workspace o de su lock actual y
  se crean subperfiles vacíos por target. La cabecera del workspace elige agente;
  el editor de perfiles se reutiliza y el subperfil es un editor de AGENTS.md en
  Ajustes → Repositorios.

Gate: `pnpm check` 945 tests, `pnpm build` 403.46 kB / 515 kB, `cargo test
--locked` 155 pasan + 3 ignorados y `clippy` limpio.

## Code Mode en el chat y en los perfiles (2026-12-06)

`develop` sobre `521edd6`. Sin release.

- **Fila Execute** en el chat: `execute` muestra código plegable, llamadas
  anidadas (`metadata.toolCalls`) y resultado; el texto visible se recorta a
  12 000 caracteres por bloque.
- **Code Mode por perfil**: interruptor en el editor que añade o quita la regla
  `execute * deny` de `permissions`. No hay campo nuevo ni migración.
- **MCP directo**: `directMcps` en el manifiesto escribe `codemode: false` al
  congelar el lock; sus tools se listan en cada request en vez de ir por
  `execute`.
- Análisis, fuentes y límites en
  [`analisis-code-mode-2026-12-06.md`](analisis-code-mode-2026-12-06.md).

Gate: `pnpm check` 953 tests, `pnpm build`, `cargo test` 156 pasan + 3 ignorados
y `clippy` limpio. Pendiente: verificación real de una part `execute` en la app.

## Code Mode completo por workspace (2026-12-06)

`develop` sobre `e4f1aa6`. Sin release.

- **Ajustes → Experimental → Code Mode completo**: escribe
  `experimental.full_codemode` en la config del workspace, como el flag de
  todos. Mete `read`, `edit`, `write`, `patch`, `shell`, `webfetch` y
  `websearch` en el catálogo de `execute`; `glob`, `grep`, `question`, `skill`
  y `subagent` siguen directas.
- El flag entra en la huella del contexto, así que activarlo estrena contexto
  (misma advertencia que `experimental.todo`).
- `experimentalTodo` y `experimentalFullCodemode` comparten el bloque
  `experimental` de la config generada.

Gate: `pnpm check` 955 tests, `pnpm build`, `cargo test` 157 pasan + 3 ignorados
y `clippy` limpio. Pendiente: verificar en una sesión real que las tools de
fichero aparecen dentro de `execute`.

## Mantenimiento de dependencias (2026-12-07)

Rama `chore/mantenimiento-dependencias-2026-12-07` desde `origin/develop`
`b0073e2`. [PR
#138](https://github.com/RoberPombo/OpenTemplates/pull/138). Criterio: solo versiones publicadas
hace **más de 3 días**; Dependabot mantiene su cooldown de 7.

- **pnpm 10.24.0 → 12.26.0**: `packageManager` y el `version` de
  `pnpm/action-setup` en los tres workflows. Lockfile regenerado con el
  documento de entorno de pnpm 12 (dos documentos YAML); Dependabot ya lo parsea
  desde el 2026-11-03 (`seguridad.md` §«pnpm 12 y el grafo de dependencias»).
  12.26.0 es la última estable (`latest`), publicada el 2026-12-02.
- **npm**: `@tauri-apps/plugin-dialog` 2.9.0, `@testing-library/user-event`
  14.6.14, `@vitejs/plugin-react` 6.3.1, `vite` 8.4.1, `oxlint` 1.96.0 y
  `oxfmt` 0.81.0. `@opencode/client` 2.4.5 ya venía de #135. Cero majors.
- **Cargo (23 de 36 actualizaciones)**: `tauri-plugin-dialog` 2.9.0,
  `tauri-plugin-fs` 2.8.0, `zbus` 6.6, `jiff` 1.1, `rustls` 0.23.48, `sha2`
  0.11.3 y parches menores. Retenidos 13 por tener menos de 3 días:
  `async-process`, `async-signal`, `brotli`, `brotli-decompressor`, `cc`,
  `find-msvc-tools`, `memchr`, `muda`, `rustc-hash`, `serde_json`,
  `signal-hook-registry`, `sync_wrapper` y `which`.
- **GitHub Actions**: `actions/setup-node` v7.2.0 y `github/codeql-action`
  v4.39.4 → v4.39.5 (`init` y `analyze` con el mismo SHA); el resto ya estaba en
  su última release con el cooldown cumplido.
- **Gate**: `pnpm install --frozen-lockfile` OK; `pnpm check` 955 tests en 103
  ficheros; `pnpm build` con chunk inicial **403,52 kB (118,29 kB gzip) / 515**;
  `cargo test --locked` 157 pasan + 3 ignorados; `clippy -D warnings` limpio;
  `pnpm audit` y `cargo audit` sin vulnerabilidades (4 crates *unmaintained* sin
  fix).

## Catálogo de skills (2026-12-08)

Rama `feature/catalogo-skills` desde `develop` `7eced82` (PR #139). [PR
#140](https://github.com/RoberPombo/OpenTemplates/pull/140). Sin release.

- **Ajustes → Biblioteca → Catálogo de skills**: fuentes Git por defecto
  (`openai/skills`, `anthropics/skills`, `cloudflare/skills`) y fuentes propias
  con nombre, repo y subcarpeta. Se pueden quitar y restaurar las de por defecto.
- **Escaneo explícito**: clon superficial con timeout de 120 s, búsqueda de
  `SKILL.md` hasta 4 niveles y lectura de `name`/`description` del frontmatter.
  Sin frontmatter se usa el nombre de la carpeta. Sin caché en este corte.
- **Instalación** en `~/.config/opencode/skills/<id>` con política
  `skip`/`overwrite` y confirmación si la skill ya existe. Se rechazan rutas
  absolutas, `..`, enlaces simbólicos y ficheros fuera de la skill; límites de
  8 MB y 500 ficheros. El repo solo se lee: nunca se ejecuta su contenido.
- **Persistencia** en `<appdata>/skill-catalogs.json`; la primera lectura siembra
  las fuentes por defecto. Tras instalar se recarga la biblioteca, así que la
  skill aparece sin reiniciar la app.
- **Fuera de este corte**: MCPs, plugins, extensiones, catálogo por API HTTP y
  caché de clones.
- Tests de dominio, casos de uso, bridge Tauri, UI y Rust con un repo git local
  de fixture (escaneo, frontmatter ausente, conflicto, sobrescritura, traversal
  y symlinks).

Gate: `pnpm check` 976 tests en 106 ficheros; `pnpm build` con chunk inicial
**407,67 kB (119,53 kB gzip) / 515**; `cargo test --locked` 164 pasan + 3
ignorados; `clippy -D warnings` limpio.

## Catálogo de MCPs (2026-12-08)

Rama `feature/catalogo-mcps` desde `develop` `b060c43` (PR #140). [PR
#141](https://github.com/RoberPombo/OpenTemplates/pull/141). Sin release.

- **Ajustes → Biblioteca → Catálogo de MCPs**: fuente integrada empaquetada
  (`context7`, `deepwiki`, `playwright`) y fuentes añadidas por URL a un JSON
  `{ version: 1, mcps: [...] }`. Se pueden quitar y restaurar la integrada.
- **Escaneo explícito**: la fuente integrada no hace red; una URL se descarga
  con timeout de 15 s y límite de 1 MB. Se validan nombre de servidor, config
  remota (`url` http(s)) o local (`command` no vacío), auth, categorías y
  duplicados. Sin caché en este corte.
- **Instalación** en `mcp` de la config global de opencode, respetando
  `mcp.servers`, un `mcp` como mapa directo o creando `{ "servers": {} }`.
  Auth `none`/`token` por header; OAuth queda fuera. Política `skip`/`overwrite`
  con confirmación y resultado por entrada.
- **JSONC con red de seguridad**: copia `<ruta>.bak` antes de reescribir, aviso
  visible de que se pierden comentarios y formato, y un JSON inválido nunca se
  pisa.
- **Persistencia** en `<appdata>/mcp-catalog-sources.json`; la primera lectura
  siembra la fuente integrada. Tras instalar se recarga la biblioteca y se
  ofrece reiniciar el workspace activo (stop + start) porque la huella incluye
  los MCPs.
- **Fuera de este corte**: OAuth, plugins, extensiones y catálogo por API HTTP.
- Tests de dominio, casos de uso, bridge Tauri, UI y Rust: parseo de fixtures,
  fusión con `mcp` directo y `mcp.servers`, colisión, token, copia del JSONC y
  restauración de fuentes.

Gate: `pnpm check` 1001 tests en 109 ficheros; `pnpm build` con chunk inicial
**411,12 kB (121,46 kB gzip) / 515**; `cargo test --locked` 174 pasan + 3
ignorados; `clippy -D warnings` limpio.

## Catálogo de plugins (2026-12-08)

Rama `feature/catalogo-plugins` desde `develop` `2cc28cf` (PR #141). [PR
#142](https://github.com/RoberPombo/OpenTemplates/pull/142). Sin release.

- **Ajustes → Biblioteca → Catálogo de plugins**: fuente integrada empaquetada
  (`opencode-notify`, `opencode-wakatime`, `opencode-helicone-session`) y fuentes
  añadidas por URL a un JSON `{ version: 1, plugins: [...] }`. Se pueden quitar y
  restaurar la integrada.
- **Escaneo explícito**: la fuente integrada no hace red; una URL se descarga
  con timeout de 15 s y límite de 1 MB. Se validan id, package spec (npm,
  scoped, versión o target git), homepage, categorías y duplicados.
- **Instalación** de package specs en `plugins` de la config global de opencode.
  La app no descarga ni ejecuta el código: opencode resuelve y cachea el paquete
  al arrancar. Política `skip`/`overwrite`, con detección de strings y entradas
  `{ "package": ... }` ya existentes.
- **Clave de opencode v2**: la config materializada del workspace pasa a escribir
  `plugins` (no la legada `plugin`) y limpia ambas claves de la config global.
- **JSONC con red de seguridad**: copia `<ruta>.bak` antes de reescribir, aviso
  visible de que se pierden comentarios y formato, y un JSON inválido nunca se
  pisa.
- **Persistencia** en `<appdata>/plugin-catalog-sources.json`; la primera lectura
  siembra la fuente integrada. Tras instalar se recarga la biblioteca y se ofrece
  reiniciar el workspace activo (stop + start).
- **Fuera de este corte**: extensiones, OAuth, marketplace y auditoría del
  código de los plugins; la UI avisa de que ejecutan código de terceros.
- Tests de dominio, casos de uso, bridge Tauri, UI y Rust: parseo de fixtures,
  fusión en `plugins`, colisión con string/objeto, copia del JSONC y
  restauración de fuentes.

Gate: `pnpm check` 1021 tests en 112 ficheros; `pnpm build` con chunk inicial
**414,13 kB (121,77 kB gzip) / 515**; `cargo test --locked` 182 pasan + 3
ignorados; `clippy -D warnings` limpio.

## Reglas AGENTS.md por capas (2026-12-10)

- **Perfil**: nueva capa global en `profiles/<id>/GLOBAL.md`, leída al congelar y
  pintada tras el AGENTS.md global real. Se edita en Biblioteca → Perfiles →
  «AGENTS.md global de la plantilla».
- **Feature**: capas propias para global (`globalInstructions`), repo principal
  (`FeatureRoot.instructions`) y cada target (`FeatureTarget.instructions`). Se
  guardan con `save_feature_agents_layer` y se editan en «Reglas de la plantilla».
- **Orden del combinado**: global real → capa global del perfil → capa global de la
  feature → worktree → AGENTS.md del checkout → repo del perfil → capa de la
  feature en el repo → subperfil → capa de la feature en el subrepo → issue. Las
  capas del perfil y de la feature van después del checkout para poder ajustar lo
  que dice el repo sin editarlo.
- **Sin tocar el equipo**: ninguna capa escribe el AGENTS.md global, el del repo ni
  el del subrepo; todo vive en `profile.lock.json` y en el contexto del worktree.
- Tests de Rust para el orden y la suma de capas, y de UI para guardar las reglas
  por alcance.

Gate: `pnpm check` 1022 tests en 112 ficheros; `pnpm build` con chunk inicial
**414,96 kB (120,79 kB gzip) / 515**; `cargo test --locked` 183 pasan + 3
ignorados; `clippy -D warnings` limpio.

## Catálogo de skills: OpenAI Plugins en vez de openai/skills (2026-12-13)

Rama `feature/catalogo-skills-plugins` desde `develop` `7f8ae6d`. Sin release.

- **Fuente por defecto nueva**: `openai/plugins` con subcarpeta `plugins` en vez
  de `openai/skills`, que está deprecado a favor de ese repo. Las skills de los
  plugins son `SKILL.md` del estándar agentskills.io, así que el catálogo las
  instala igual; el envoltorio de plugin de Codex (`.codex-plugin/plugin.json`,
  `.mcp.json`, `commands/`, `hooks.json`) no entra aquí.
- **Sin repetidos**: escanear el repo entero no devuelve nada (las skills quedan
  a cinco niveles), pero con la subcarpeta `plugins` salen **511 con id único**;
  los cinco nombres que aparecen en dos plugins se quedan una vez. Se pierden 32
  por el límite de 4 niveles (subskills de `build-report`, variantes por
  plataforma de `zoom` y los fixtures de `plugin-eval`).
- **Migración del store**: `skill-catalogs.json` pasa a `version: 2`; la fuente
  `openai/skills` sin subcarpeta se sustituye por la de plugins en el mismo sitio
  y conserva su antigüedad. Las fuentes propias y las que el usuario apuntó a una
  subcarpeta concreta no se tocan.
- `cloudflare/skills` se queda junto a `plugins/cloudflare` aunque compartan 6
  nombres: el repo del fabricante trae 25 skills frente a las 9 del paquete.
- Tests de Rust para la siembra, la migración, el respeto a una subcarpeta propia
  y la idempotencia de la segunda lectura.

Gate: `pnpm check` 1022 tests en 112 ficheros; `pnpm build` con chunk inicial
**414,96 kB (121,98 kB gzip) / 515**; `cargo test --locked` 185 pasan + 3
ignorados; `clippy -D warnings` limpio.

## MCPs de openai/plugins en el catálogo integrado (2026-12-13)

Rama `feature/catalogo-mcp-plugins` desde `develop`. Sin release.

- **19 servidores remotos nuevos** en `mcp_catalog_default.json`, que pasa de 3
  a 22 entradas: Atlassian Rovo, Canva, ClickUp, Cloudflare, Consensus, Datadog,
  Dropbox, Figma, Granola, Higgsfield, Linear, monday.com, Notion, PostHog,
  Sentry, Stack Overflow for Agents, Stripe, Supabase y Vercel. Salen de los
  `.mcp.json` de `openai/plugins`, donde 27 de los 33 servidores son `http` y se
  traducen a `type: "remote"` tal cual.
- **Fuera**: los 6 locales (`command` con `./mcp/*` dentro de la carpeta del
  plugin, que no existe si no se instala el plugin entero) y los que en el repo
  traen un cliente OAuth de Codex ya registrado (GitHub/Copilot, Gmail,
  Calendar, Drive, Slack, Airtable, Shopify y Zoom). Los añadidos van con
  `auth: none`: la OAuth la resuelve opencode al conectar.
- Descripciones y categorías en español, homepage del manifiesto del plugin
  cuando existe, y orden por `id`. El test de la fuente integrada valida las 22
  entradas y su unicidad.

Gate: `pnpm check` 1022 tests en 112 ficheros; `pnpm build` con chunk inicial
**414,96 kB (121,98 kB gzip) / 515**; `cargo test --locked` 185 pasan + 3
ignorados; `clippy -D warnings` limpio.

## Editor de perfiles con pestañas y catálogo integrado (2026-12-14)

Sobre `develop`. Sin release.

- **Ajustes → Perfiles solo lista**: cada perfil es una tarjeta con descripción,
  id, revisión, modelo por defecto, número de agentes/skills/MCPs/comandos/plugins
  y si Code Mode está activo. Crear y editar abren el mismo modal; desaparece el
  formulario incrustado en la lista.
- **Modal con pestañas**: Base (nombre, descripción, revisión calculada solo de
  lectura y Code Mode), AGENTS.md, Modelos, Skills, Plugins, MCPs y Agentes; el
  id interno no se muestra y Agentes queda al final, después de las skills y los
  MCPs. Cada pestaña de catálogo escanea sus fuentes y permite instalar.
- **AGENTS.md reales**: la pestaña muestra y edita el `AGENTS.md` global de la
  máquina y, si el perfil está asignado a un repo, el `AGENTS.md` real de ese
  repo (con selector cuando hay varios). Las antiguas capas propias del perfil
  quedan en un desplegable, sin perder el aislamiento entre workspaces.
- **Catálogo dentro del perfil**: además de la biblioteca instalada, cada pestaña
  escanea sus fuentes y permite instalar skills y MCPs al marcarlos. Los plugins
  del catálogo se guardan como package specs del perfil (`pluginPackages`) y se
  cargan al materializar el contexto sin tocar la config global; los MCPs que
  exigen token remiten al catálogo de Biblioteca.
- **Backend**: `ProfileManifest.pluginPackages` y `ProfileLock.pluginPackages`;
  `render_config` une los package specs a los paths de plugins congelados. Nuevos
  comandos `machine_agents_md`/`save_machine_agents_md` y
  `repo_agents_md`/`save_repo_agents_md` para leer y reescribir los ficheros
  reales.
- Tests de UI para el listado, las pestañas, AGENTS.md, modelos y el guardado; test
  de Rust para la unión de package specs.

Gate: `pnpm check` 1023 tests en 112 ficheros; `pnpm build` con chunk inicial
**415,44 kB (122,08 kB gzip)**; `cargo test` 186 pasan + 3 ignorados.

## CodeQL obligatorio como análisis de seguridad (2026-12-18)

Sobre `develop`.

- **Workflow `codeql.yml`**: jobs `Analyze (<lenguaje>)`, `github/codeql-action`
  v4.39.7 pinneado por SHA en `init` y `analyze` (y `actions/checkout` v7.0.1),
  `concurrency` por `github.workflow` y `github.ref`; análisis en `main`,
  `develop`, PR contra ambas, semanal y manual.
- **Ruleset `Checks en verde en main y develop`**: checks requeridos
  `Analyze (javascript-typescript)` y `Analyze (rust)` junto a `PR Checks`, y
  regla `code_scanning` con CodeQL (`alerts_threshold: errors_and_warnings`,
  `security_alerts_threshold: high_or_higher`).
- **Dependabot**: ecosistema `github-actions` con grupo `codeql-action*` y
  cooldown de 7 días.

## Mantenimiento de dependencias (2026-12-18)

Rama `chore/mantenimiento-dependencias-2026-12-18` desde `origin/develop`
`b75cea0`. [PR
#155](https://github.com/RoberPombo/OpenTemplates/pull/155). Sin release.
Criterio: solo versiones publicadas hace **más de 3 días**; Dependabot mantiene
su cooldown de 7.

- **Node 24.19.0 → 26.15.0** (LTS Lithium) en `pr-check.yml` y
  `tauri-release.yml`. 26.15.1 (2026-12-17) queda retenida por el cooldown.
- **pnpm 12.26.0 → 12.29.0**: `packageManager` y el `version` de
  `pnpm/action-setup` en los tres workflows; lockfile regenerado con pnpm 12.29.0.
  12.30.0 y 12.30.1 quedan retenidas por el cooldown.
- **npm**: `@opencode/client` 2.5.1, `@tauri-apps/cli` 2.13.1,
  `@testing-library/user-event` 14.6.15, `@types/react` 19.3.4, `jsdom` 31.3.0,
  `oxfmt` 0.83.0, `oxlint` 1.98.0 y `vite` 8.4.4. Retenidas por menos de 3 días:
  `@base-ui/react` 1.10.0, `@opencode/client` 2.6.x y `typescript` 7.1.2.
- **Gate**: `pnpm check` 1023 tests en 112 ficheros; `pnpm build` con chunk
  inicial **415,03 kB (120,78 kB gzip) / 515**; `cargo test --locked` 186 pasan +
  3 ignorados; `clippy -D warnings` limpio; `pnpm audit --prod` sin
  vulnerabilidades.

## Endurecer análisis estático y suministro (2026-12-18)

Rama `ci/endurecer-analisis-seguridad` desde `origin/develop`.

- **Clippy en PR**: `cargo clippy --all-targets -- -D warnings` en
  `pr-check.yml`.
- **Dependencias en PR**: `pnpm audit --prod --audit-level high` y
  `cargo-deny` con `src-tauri/deny.toml` (advisories, licencias, bans, fuentes)
  mediante `EmbarkStudios/cargo-deny-action` pinchado por SHA.
- **Auditoría semanal reproducible**: `cargo-audit` fijado a `0.23.0` en
  `security-audit.yml`.
- **Secretos en local**: `.githooks/pre-commit` ejecuta `gitleaks` sobre lo
  preparado si está instalado (activado con `pnpm hooks`).
- **Cargo**: `license = "MIT"` en `src-tauri/Cargo.toml` y actualización de
  `serde`/`serde_core`/`serde_derive` `1.0.229` (yanked) a `1.0.230`.
- **Verificación**: `cargo clippy --all-targets -- -D warnings` limpio,
  `cargo-deny check` ok en advisories/bans/licenses/sources, `pnpm audit --prod`
  sin vulnerabilidades, `cargo test --locked` y `pnpm check` verdes.

## `@opencode/client` 2.6.7 y exportación Markdown (2026-12-24)

Rama `feature/opencode-2-6-novedades` desde `develop`. Sin release.

- **Cliente**: `@opencode/client` 2.5.1 → 2.6.7 exacto; lockfile regenerado con
  pnpm 12.29.0. No se usa ninguna API eliminada (`experimental.secret.*`).
- **Exportación Markdown**: `sessionToMarkdown` en `domain/chat/markdownExport`
  pinta título, usuario/agente, razonamiento en cita, herramientas con estado y
  adjuntos; saneado reutilizado (`sanitizeTransfer`). La paleta registra
  `session.export-markdown` y `suggestedSessionFileName` admite `.md`.
- **Tauri**: `begin_session_file` acepta `format` (`json`/`markdown`), filtra el
  diálogo por extensión y permite escribir `.md` con ticket; la importación
  sigue aceptando solo `.json`. Tests de formato y extensión.
- **Verificación**: `pnpm check` 1032 tests en 113 ficheros; `pnpm build` con
  chunk inicial **416,25 kB (121,07 kB gzip) / 515**; `cargo test --locked` 188
  pasan + 3 ignorados; `cargo clippy --all-targets --locked -- -D warnings`
  limpio. `cargo fmt --check` sigue señalando `git.rs` (ajeno a este cambio).
  Pendiente: prueba manual contra `opencode serve` v2.6.x (la máquina tiene
  v2.4.5).

## Inspector de contexto de sesión (2026-12-24)

Rama `feature/contexto-inspector` desde `develop` `0060956`. T1 de la fase 2 de
opencode 2.6.

- **Dominio** (`src/domain/chat/context.ts`): tipos estructurales de
  `SessionContextUsageInfo` y `SessionContextUsageRawInfo`, normalización
  tolerante, ratios de ventana/trigger/caché, aviso de compactación cercana,
  etiquetas de buckets y de slot/rol, agrupación del prompt crudo y recorte de
  textos a 2.000 caracteres.
- **Puerto y adaptador**: `session.contextUsage` y `session.contextRaw` en
  `ChatGateway`/`ChatServer`; `OpencodeChatGateway` estrecha en
  `opencodePayloads` y degrada a `null` si el endpoint no existe o falla.
- **UI**: nueva pestaña «Contexto» en el riel derecho (Resumen, Contexto,
  Cambios, Ficheros, Terminal y Vista) con barra medido/límite y marca del
  trigger, aviso cerca/al alcanzar el trigger, buckets legibles con top items,
  caché, compactaciones, pasos y media; prompt crudo opt-in agrupado por
  slot/rol y recortado. El hook lo pide solo con la pestaña activa y el crudo
  bajo demanda.
- **Tests**: dominio, payloads, hook, Inspector, WorkspaceView y fake con
  payloads válidos por defecto.
- **Gate**: `pnpm check` 1049 tests en 114 ficheros; `pnpm build` con chunk
  inicial **421,38 kB (122,62 kB gzip) / 515**; `pnpm check:bundle` dentro del
  presupuesto. Sin cambios en Rust. Pendiente: verificación manual contra
  `opencode serve` v2.6.x (la máquina tiene v2.4.5).

## Visor de logs de sesión (2026-12-24)

Rama `feature/logs-sesion` desde `develop` (`0060956`). [PR
#168](https://github.com/RoberPombo/OpenTemplates/pull/168). Tarea T2 de la fase 2
de opencode 2.6; sin release.

- **Puerto y adaptador**: `ChatGateway.session.log` / `ChatServer.session.log`
  reciben `{ sessionID, after?, follow?, signal? }` y devuelven un
  `AsyncIterable`; el adaptador llama a `sdk.experimental.session.log` con el
  `AbortSignal` en `RequestOptions` y estrecha cada `SessionLogItem` con
  `toSessionLogLine` en `data/opencodePayloads.ts`. Los eventos desconocidos se
  pintan por su tipo sin romper el stream; los payloads sin tipo se descartan.
- **Dominio**: `domain/chat/logs.ts` con `SessionLogLine`, clasificación de
  nivel (error/aviso/info/debug), ring buffer de 500 líneas, último `seq` y
  formato de hora local. Sin React ni SDK.
- **UI**: pestaña propia **Logs** en el riel del workspace (Inspector,
  `DockRail` y persistencia de pestaña por workspace). `SessionLogsPanel` usa
  `useSessionLogs`, que abre el stream con `follow`, cancela con
  `AbortController` al pausar, cambiar de sesión o desmontar, limpia el buffer
  al cambiar de sesión y no reconecta en bucle: ante error o cierre natural
  ofrece «Reconectar» manual; al reanudar envía `after` con la última secuencia.
  Estado vacío y error legible.
- **Tests**: dominio (`sessionLogs.test.ts`), estrechado de payloads, adaptador
  con async iterable falso (follow/after, cancelación y propagación de errores),
  hook (ring buffer, pausa/reanudación, cambio de sesión, error sin tormenta,
  desmontaje) y UI (vacío, líneas, pausa/reconexión y error), más integración en
  `WorkspaceView`. `src/tests/fakes.ts` añade `session.log` y `sessionLogStream`
  de forma compatible con los tests existentes.
- **Gate**: `pnpm check` 1058 tests en 117 ficheros; `pnpm build` correcto con
  chunk inicial **421,36 kB (122,49 kB gzip) / 515**; `pnpm check:bundle` en
  verde. Sin cambios en Rust.
- **Pendiente**: validar el visor contra `opencode serve` 2.6.x real
  (`experimental.session.log` con `follow` y `after`); la máquina tiene v2.4.5.

## Caché condicional ETag/304 en catálogos (2026-12-24)

Rama `feature/etag-catalogos` desde `develop` (`0060956`)
([PR #169](https://github.com/RoberPombo/OpenTemplates/pull/169)). Sin release.

- **Envoltorio de fetch**: `createCatalogEtagFetch` en
  `src/data/catalogEtagFetch.ts`, conectado en `createChatGateway`. Cachea en
  memoria (64 entradas, desalojo FIFO/LRU simple) los GET de `/api/config`,
  `/api/config/shell`, `/api/model`, `/api/provider`, `/api/agent`, `/api/skill`,
  `/api/project` y `/api/location`. La clave separa por URL y credenciales;
  guarda cuerpo + ETag + cabeceras relevantes, reenvía `If-None-Match` y ante un
  304 reconstruye una `Response` 200 con el cuerpo cacheado.
- **No cachea**: errores, respuestas sin ETag, streams (`/api/event`), peticiones
  no-GET, rutas no permitidas, otros orígenes ni credenciales distintas. Si un
  200 cambia de cuerpo/ETag, actualiza la entrada; si viene sin ETag, la invalida.
- **Tests**: 9 unitarios del envoltorio con `fetch` falso (200+ETag, 304, cambio
  de cuerpo/ETag, sin ETag, error, no-GET/ruta no permitida, límite de entradas,
  `/api/event`, auth/origen y `Request`) y 1 de integración del gateway con el
  SDK y `fetch` global falso.
- **Gate**: `pnpm check` 1042 tests en 115 ficheros; `pnpm build` con chunk
  inicial **418,55 kB (121,79 kB gzip) / 515**; `pnpm check:bundle` dentro del
  presupuesto. Sin cambios en Rust.
- **Pendiente**: verificación manual del 304 con `opencode serve` 2.6.x (la
  máquina tiene v2.4.5).

## Panel de media con `session_asset` (2026-12-24)

Rama `feature/media-session-assets` desde `develop`. Sin release.

- **Spike SDK (`@opencode/client` 2.6.7)**: `experimental.session.asset` es
  `GET /api/experimental/session/{sessionID}/asset` con filtros (`type[]`,
  `order`, `counts`, `source`, `messageID`, `distinct`, `limit`, `cursor`) y
  respuesta `{ data, cursor: { next? }, counts? }`; `SessionAssetInfo` incluye
  `type`, `mime`, `name`, `blobID`, `path`, `bytes`, `size`, `durationMs`,
  `text`, `source` y tiempos. El contenido binario se pide por `blobID` con
  `experimental.blob.content` (`/api/experimental/blob/{blobID}/content`);
  `media.get` usa un `hash` que el asset no expone. Sin servidor 2.6.x real en
  la máquina (v2.4.5): queda pendiente la verificación manual con el flag
  `experimental.session_asset` activo.
- **Config**: flag opt-in por workspace `experimental_session_asset` →
  `experimental.session_asset: true` en `render_config` (patrón de
  `experimental_todo`), campo en `Workspace`, comando `update_workspace`, tipo
  TS, hook de ajustes y checkbox en Ajustes → Experimental. Test de render Rust.
- **Dominio/puerto/adaptador**: `domain/chat/media.ts` con tipos y agrupación,
  filtros, etiquetas, metadatos y detección de eventos `session.asset.*`;
  `ChatGateway`/`ChatServer` añaden `asset.list` (cursor/tipo/counts) y
  `asset.content`; `OpencodeChatGateway` delega en el SDK y `opencodePayloads`
  estrecha páginas, entradas y eventos (`sessionAsset`/`sessionAssetRemoved`).
- **UI**: pestaña «Media» en el riel del inspector con hook `useSessionAssets`
  (paginación por cursor, filtro por tipo, reintento y refresco por eventos sin
  sondear), agrupación por tipo, miniaturas de imagen ampliables, texto de
  documentos y apertura bajo demanda de vídeo/audio por `blobID`. Con el flag
  apagado no se hace ninguna petición ni suscripción y se explica cómo activarlo.
- **Tests**: dominio de media, payloads, hook, `MediaPanel`, integración en
  `WorkspaceView`, ajustes y config Rust.
- **Verificación**: `pnpm check` 1060 tests en 116 ficheros; `pnpm build`
  correcto; `pnpm check:bundle` **420,14 kB (122,34 kB gzip) / 515**;
  `cargo fmt --check` limpio; `cargo test --locked` 189 pasan + 3 ignorados;
  `cargo clippy --all-targets --locked -- -D warnings` limpio. Pendiente:
  verificación manual contra `opencode serve` 2.6.x.

## Descubrimiento de modelos en proveedores propios (2026-12-24)

Rama `feature/provider-discovery` desde `develop` (`0060956`). Tarea T5 de
`docs/tareas-opencode-2.6-fase2-2026-12-24.md`. Sin release.

- **Superficie**: campo opcional `providerDiscovery` en `ProfileManifest` y
  `ProfileLock` (mapa `proveedor → openai|openrouter|litellm`). El editor de
  perfiles (pestaña Modelos) lista los ids de `providers` de la config global
  vía el nuevo comando Tauri `list_provider_ids` y permite activar o quitar el
  formato por proveedor; la tarjeta del perfil resume cuántos van activos.
- **Config**: `render_config` inyecta `providers.<id>.discovery.format` sobre el
  proveedor heredado de la config global, preservando el resto de campos y un
  `discovery.path` existente. Si el proveedor no existe en la config global,
  emite warning y no lo crea. El campo se omite al serializar si está vacío para
  no romper perfiles ni locks antiguos, y entra en la huella del contexto (los
  workspaces existentes actualizan base para aplicarlo).
- **Dominio/UI**: `domain/profiles/providerDiscovery` valida y limpia el mapa;
  `ModelCatalogGateway` añade `providers()` y el adaptador Tauri lo conecta al
  comando. Tests de dominio, configuración Rust, freeze/serialización, comando
  de ids y UI del editor y la lista.
- **Decisión**: no se abre editor de config global ni se define el proveedor
  propio desde la app; se enlaza el descubrimiento al perfil porque los modelos
  y el resto del contexto ya viven ahí y así el ajuste se congela por worktree.
  Un workspace ad-hoc sin perfil sigue heredando `providers` tal cual de la
  config global.
- **Verificación**: `pnpm check` 1037 tests en 114 ficheros; `pnpm build` con
  chunk inicial **416,33 kB (121,08 kB gzip) / 515**; `pnpm check:bundle` dentro
  de presupuesto; `cargo test --locked` 192 pasan + 3 ignorados;
  `cargo clippy --all-targets --locked -- -D warnings` y `cargo fmt --check`
  limpios.
- **Pendiente**: prueba manual contra `opencode serve` v2.6.x con un proveedor
  propio real (la máquina tiene v2.4.5); los tests usan fakes y configs
  renderizadas.

## Preview con ancho completo (2026-12-24)

Rama `feature/preview-fullwidth` desde `develop` `0060956`. Sin release.

- **Ancho completo**: toggle persistente por workspace en el dock de preview
  (`opentemplates:preview-fullwidth:<workspaceId>`, `usePreview` + `PreviewDock`)
  que hace que el iframe ocupe todo el ancho del panel sin padding ni marco;
  elegir un dispositivo lo desactiva. Tests de UI y de restauración de la
  preferencia en `PreviewDock.test.tsx`.
- **HTML inline local**: valorado y **no implementado**. El dock solo
  previsualiza URLs `http(s)` de loopback mediante iframe + sondeo; un HTML local
  requeriría un comando Tauri nuevo y un servidor loopback dedicado con allowlist
  de rutas, límites y ticket (o inyectarlo con `srcdoc`/innerHTML, heredando el
  origen/CSP de Tauri y obligando a relajar `script-src`/`style-src` o exponer
  IPC). No se cambia CSP, capabilities ni sandbox; motivo y decisión en
  `docs/handoff.md`.
- **Verificación**: `pnpm check` 1034 tests en 113 ficheros; `pnpm build`
  correcto con chunk inicial **416,31 kB (121,08 kB gzip) / 515**; `pnpm
  check:bundle` dentro del presupuesto. Sin cambios en Rust (no aplican cargo
  test/clippy/fmt). No usa `opencode` 2.6.x; comprobación visual del toggle en
  ventana Tauri pendiente junto al resto de verificación manual de preview/CSP.

## Handoff, política de modelos y delegación (2026-12-29)

Rama `feature/handoff-modelos-agentes` desde `develop` (`d8b7ce0`), tres commits
sin PR todavía: `4158e1c`, `cabbe18` y `fd8c1a6`. Sin release.

- **Handoff manual** (`4158e1c`): `domain/chat/handoff` construye el prompt
  estructurado con destino, objetivo activo y nota libre; `useChatHandoff`
  aplica `switchModel`/`switchAgent` reales, actualiza selección/preferencias y
  envía el traspaso; botón y `HandoffDialog` en el chat. Bloqueado con turno en
  curso, revert marcado o inbox pendiente. Tests de dominio, diálogo y flujo.
- **Política de modelos** (`cabbe18`): `ModelPolicy` opcional en
  `ProfileManifest` (`agents`, `steps`, `escalation`; Rust serde camelCase, fuera
  de huella/lock). Dominio `domain/models/policy` con precedencia
  `steps[step] > agents[agent] > fallback` y validación `provider/model`.
  `LaunchStep`/`LaunchCoordinator` aplican el modelo al crear la sesión; el chat
  aplica el modelo del agente al cambiarlo; el editor de perfiles edita y limpia
  la política; `HandoffDialog` ofrece «Escalar a …». Tests TS/Rust.
- **Delegación acotada** (`fd8c1a6`): dominio `domain/delegation` (contrato
  tarea/contexto/criterio, límites: profundidad 2 y 3 activas por workspace,
  presupuesto > 0, serialización tolerante), hook `useChatDelegations` (sesión
  hija con `parentID` y metadata, seguimiento SSE, corte por presupuesto,
  persistencia, reconciliación al montar, aviso al padre único con reintento) y
  UI `DelegateDialog`/`DelegationsPanel`. `session.create` acepta `parentID`;
  resumen de mensajes compartido en `domain/chat/summary`.
- **Decisión**: el handoff y la política viven en la app (sin tocar config ni
  huella); la delegación es entre sesiones del mismo worktree/servidor, con
  humano en el bucle y sin orquestador multi-CLI. La delegación iniciada por el
  propio agente (tool/MCP) queda para después.
- **Verificación**: `pnpm check` en verde con **1403 tests en 157 ficheros**;
  `cargo test --locked` 218 pasan + 3 ignorados; `cargo clippy --all-targets
  --locked -- -D warnings` y `cargo fmt --check` limpios (comprobados tras la
  tarea 2; la tarea 3 no toca Rust). Pendiente: prueba manual contra `opencode
  serve` 2.6.x y PR a `develop`.
