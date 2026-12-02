# Pi como motor de OpenTemplates: análisis

Fecha: 2026-11-30 · Rama: `chore/ejecutar-verificacion` · OpenTemplates 0.2.2

Alcance: análisis de solo lectura. No se ha modificado código de la app. Las
mediciones se hicieron en esta máquina (Linux/Wayland) con la instalación local;
sirven para comparar órdenes de magnitud, no como benchmark de producto.

Versiones observadas:

| Pieza | Versión |
|---|---|---|
| opencode | 2.4.2 (`~/.opencode/bin/opencode`, 263 MB) |
| `@opencode/client` | 2.4.2 |
| Pi | 1.7.0 (`~/.pi/agent/install/releases/1.7.0`, 168 MB + Node 22.19+) |
| `@earendil-works/pi-coding-agent` | 1.7.0 |

## Veredicto

**No compensa sustituir opencode por Pi ahora mismo.** Pi no es un reemplazo
directo del motor que OpenTemplates consume: no ofrece un servidor multi-sesión,
y la app no es un chat sobre un CLI, es un servidor de workspace por contexto con
sesiones concurrentes, permisos interactivos, agentes, consumo, MCP en caliente y
terminal PTY. Casi todo eso lo pone opencode hoy; con Pi habría que construirlo en
la app o en extensiones.

Pi sí tiene sentido si el producto decide pivotar a un harness mínimo,
extension-first y terminal-first, o si se quiere ofrecer **elección de motor** como
estrategia. En ese caso la decisión correcta no es "cambiar el motor", sino:

1. definir un contrato de motor neutral (hoy el puerto existe, pero tiene forma de
   opencode);
2. sacar de opencode lo que no es del motor (terminal, ficheros, git, proyectos,
   worktrees);
3. hacer un spike de 2 semanas con Pi antes de comprometer nada.

La ventaja medida de Pi es real pero pequeña: **68 MB PSS en reposo frente a 90 MB
de `opencode serve`**, y arranca 0,12 s más lento. Con tres contextos ahorra unos
66 MB en el escenario de `docs/eleccion-stack.md` (680 MB–1 GB total). No justifica
una reescritura de meses.

## El caso concreto: una sesión por template

La pregunta no es si Pi es mejor en abstracto, sino si su menor coste por proceso
compensa cuando cada template/perfil abre su propio contexto. Ahí Pi no tiene un
modo que gane a la vez en las dos dimensiones que importan: **coste por proceso** y
**varias sesiones por contexto**.

Medido en esta máquina (PSS, configuración vacía, sin MCPs, sin llamadas al
modelo):

| Escenario | opencode | Pi RPC (un proceso por sesión) | Pi SDK (un proceso multi-sesión) |
|---|---:|---:|---:|
| 1 template, 1 sesión | 90 MB | 68 MB | 93 MB |
| 3 templates, 1 sesión cada uno | 270 MB | 204 MB | ~279 MB (3 sidecars) |
| 1 template, 3 sesiones | 90 MB | 204 MB | 97 MB |
| 3 templates, 3 sesiones cada uno | 270 MB | 612 MB | ~291 MB (3 sidecars) |

Lectura:

- **Una sola sesión por template**: Pi RPC ahorra 22 MB por template (24%). Con
  tres templates son 66 MB; si cada uno arranca un MCP de 41 MB, el ahorro baja al
  17% del conjunto motor+MCP. En el escenario de 680 MB–1 GB es un 7–10%, no un
  cambio de orden.
- **Dos o más sesiones por template** (historial abierto, pasos de feature, race):
  Pi RPC paga 68 MB por cada sesión y pierde claramente. El SDK de Pi sí aloja
  varias sesiones en un proceso (93–97 MB con 3), pero entonces cuesta lo mismo
  que `opencode serve` y desaparece la ventaja.
- **Un único sidecar Pi para todos los templates**: sería ~90 MB + 1–2 MB por
  sesión, mucho más barato que N servidores. Pero rompe el aislamiento por
  proceso: todas las sesiones y extensiones comparten un runtime con permisos
  equivalentes, y una extensión de un template podría ver credenciales y sesiones
  de otro. No encaja con el invariante de "workspaces aislados".

Dicho de otro modo: **Pi es más ligero justo cuando la app deja de necesitar el
servidor multi-sesión; cuando lo necesita, Pi cuesta como opencode**. El ahorro de
22 MB/template no compensa las capacidades de harness que habría que reconstruir.
Además, opencode ya arranca en 0,15 s y su proceso es único por contexto; el coste
real de abrir muchos templates no está en el motor, está en los MCPs y en no
suspender contextos inactivos (pendiente ya identificado en `handoff.md`).

### ¿Y la configurabilidad?

Pi es más configurable a nivel de ficheros: `agent-dir` con `settings.json`,
`mcp.json`, `models.json`, skills, prompts y extensiones, sin DB ni servidor HTTP.
Eso simplifica el aislamiento y el supervisor (no hay puerto, password, CORS ni
sync de credenciales). Pero la app ya abstrae la configuración en perfiles: el
usuario elige agentes, skills, MCPs, comandos y plugins, no edita `opencode.json`.
El renderizador de Pi sería más simple en algunas partes y más complejo en otras,
porque tendría que inventar lo que opencode da hecho: permisos, agentes, todos,
runtime MCP e índice de sesiones.

La única ventaja de harness que sí merece medirse es el **codemode / deferred tool
loading** de Pi: con templates que acumulan muchos MCPs, no declarar todos los
esquemas de tools al modelo reduce tokens y puede mejorar coste y latencia. Es una
hipótesis real, pero independiente de la memoria y no está cuantificada; habría que
medir tokens de contexto y latencia con un template de N MCPs antes de usarla como
argumento. OpenCode ya recorta por agentes/permisos y el coste de tools no es el
cuello principal en el escenario actual.

## Una sesión por trabajo: cuándo es viable

Una sesión por trabajo **sí tiene sentido**, y de hecho ya existe en la app: cada
paso de una feature guarda su `sessionId` y cada corrida de una carrera crea la
suya. El error sería confundir "sesión" con "contexto". La unidad cara no es la
sesión: es el **contexto** (proceso, configuración renderizada, conexiones MCP y
DB/JSONL). Se pueden tener muchas sesiones por contexto; lo que no se puede es
tener muchas sesiones por proceso sin pagar proceso.

La forma eficiente es:

- **perfil/template** = qué skills, MCPs, agentes y permisos se cargan;
- **contexto** = una materialización de ese perfil para una raíz de repo e
  instrucciones compartidas;
- **sesión** = un trabajo concreto (issue, paso, PR o carrera), con su worktree y
  su historial;
- **muchas sesiones por contexto**, una por trabajo.

Eso es justo lo que opencode ya soporta: un `opencode serve` por contexto y N
sesiones dentro. En Pi RPC cada sesión es un proceso, así que "una sesión por
trabajo" se convierte en "un proceso por trabajo" y deja de compartir nada.

### El detalle que hoy rompe el compartir

La huella del contexto incluye el `AGENTS.md` combinado, y ese `AGENTS.md` lleva
una sección con el issue (`build_agents_md` en `config.rs`). Por tanto, dos
trabajos del mismo perfil y repo pero con issues distintos generan huellas
distintas: **ya hoy cada issue puede acabar con su propio servidor y su propio
juego de MCPs**, aunque el template sea el mismo. `ISSUE.md` ya se escribe aparte;
la sección del issue en `AGENTS.md` es la que fuerza el contexto nuevo.

Si se quiere una sesión por trabajo compartiendo contexto, lo primero no es
cambiar de motor: es sacar la identidad del trabajo (issue, título, URL) del
`AGENTS.md` y pasarla en el prompt o en la metadata de la sesión. Así el contexto
se comparte por perfil+repo y cada trabajo solo añade una sesión.

### Coste según lo que se comparta

Orden de magnitud con los datos medidos (contexto 90 MB en opencode, 68 MB en Pi
RPC, MCP de 41 MB; sesiones de Pi SDK a 1–2 MB):

| Escenario | opencode | Pi RPC | Pi SDK (sidecar) |
|---|---:|---:|---:|
| 10 trabajos, mismo perfil/repo, 1 MCP compartido | 1 contexto: ~131 MB + sesiones | 10 × (68+41) ≈ 1.090 MB | ~90 + 20 + MCP; ~150 MB si comparte MCP, ~560 MB si cada sesión abre el suyo |
| 10 trabajos, cada uno con su MCP | 10 × (90+41) ≈ 1.310 MB | 10 × (68+41) ≈ 1.090 MB | ~90 + 20 + 410 ≈ 520 MB, pero todo en un proceso |
| 1 trabajo, 1 sesión | 90 MB | 68 MB | 93 MB |
| 1 trabajo, 3 sesiones | 90 MB | 204 MB | 97 MB |

Los números de opencode con sesiones no se midieron (la auth del `serve` lo
impidió); su coste marginal es bajo por diseño porque comparten proceso y MCPs.
Los de Pi SDK son medidas reales de PSS; el coste de MCP por sesión es la parte que
habría que validar, porque la extensión MCP se conecta en `session_start` de cada
sesión y no está documentado que el SDK comparta conexiones entre sesiones.

Conclusión: **compartir skills y MCPs no es un requisito de viabilidad, es lo que
hace barato el modelo.** Si los trabajos comparten perfil y MCPs, opencode ya lo
resuelve con un contexto y muchas sesiones; Pi RPC no lo aprovecha y duplica MCPs
por trabajo. Si cada trabajo tiene su propio MCP, el contexto aislado es inevitable
y Pi RPC ahorra 22 MB por trabajo, pero sigue pagando su MCP y perdiendo el harness.
Solo compensa si los trabajos son de verdad aislados o secuenciales, no si muchos
trabajos del mismo template conviven.

## Qué diferencia a los dos motores

| Dimensión | opencode | Pi |
|---|---|---|
| Modelo de ejecución | `opencode serve`: un proceso HTTP/SSE por contexto, muchas sesiones | CLI con TUI, `--print`, `--mode json`, `--mode rpc` (JSONL por stdio) o SDK Node/Bun |
| Servidor oficial | Sí, pensado para clientes | No hay servidor HTTP oficial; RPC es un proceso por sesión activa y el SDK permite varias `AgentSession` en un proceso Node |
| Sesiones | DB propia por contexto; listar, archivar, exportar, fork, stats | JSONL en árbol por directorio de trabajo; el SDK tiene `SessionManager`, el RPC no lista sesiones |
| Configuración | `opencode.json` renderizado, agentes, comandos, plugins, permisos, MCP, skills | `agent-dir` (`settings.json`, `mcp.json`, `models.json`, `auth.json`, extensions, skills, prompts) y `.pi/` del proyecto |
| Permisos | Sistema nativo con dock y respuestas | No hay popups por diseño; se construyen con una extensión sobre `tool_call` |
| Agentes | Catálogo de agentes (build/plan/subagentes) | No hay agentes integrados; subagentes y planes son extensiones/paquetes |
| Todos | Eventos de sesión | No hay to-dos integrados; extensión |
| MCP | Runtime con connect/disconnect y estado | Integrado desde 1.0; configuración + `/reload`/reinicio, sin API RPC de connect/disconnect |
| Modelos y auth | Catálogo vía CLI/models.dev, auth de proveedores | `get_available_models` rico, 15+ proveedores, OAuth (incluye suscripciones) |
| Consumo | `session.stats`, `usage.limits`, coste por modelo | `get_session_stats` por sesión; no hay equivalente documentado a `usage.limits` |
| Terminal | PTY + WebSocket del servidor | Solo la tool `bash`; no hay PTY de usuario |
| Ficheros, VCS, diff, worktrees | API del servidor | No hay API; la app ya tiene parte en Rust y tendría que completarla |
| Empaquetado | Binario único de 263 MB | 168 MB + runtime Node 22.19+ (el instalador oficial lo gestiona) |
| Licencia | MIT | MIT |

La diferencia importante no es de calidad: es de **forma**. OpenTemplates está
construido sobre la forma "servidor con muchas sesiones" de opencode; Pi está
construido sobre la forma "un agente, un proceso, extensiones".

## Cuánto está acoplada la app

### Backend Rust

| Zona | Qué hace | Acoplamiento |
|---|---|---|
| `server.rs` | Lanza `opencode serve`, sincroniza credenciales, detecta "server listening", para el proceso | Alto |
| `runner.rs` | Un servidor por huella, dueños workspace/feature, `OPENCODE_BIN` | Alto |
| `context.rs` | Huella = raíz + config renderizada + `AGENTS.md`; directorio `xdg/opencode` | Alto |
| `config.rs` | Renderiza `opencode.json`, agentes, skills, permisos, plugins, MCP, tools | Muy alto |
| `library.rs` | Descubre agentes, comandos, plugins y skills globales de opencode y compatibles | Alto |
| `model.rs` / `commands.rs` | Catálogo con `opencode models` + models.dev; 64 comandos Tauri, varios de contexto/perfil | Medio |
| `git.rs`, `features.rs`, `gh.rs`, `preview*`, `profiles.rs` | Producto propio: worktrees, features, GitHub, preview, perfiles | Bajo o nulo |

Los invariantes de `handoff.md` son explícitos: un `opencode serve` por huella,
`OPENCODE_DB`, `OPENCODE_DISABLE_PROJECT_CONFIG=1`, auth compartida, skills
aisladas por allowlist de permisos, permisos respondidos en el dock, y multi-run
sobre **un solo proceso de workspace con sesiones en directorios distintos, no N
procesos**. Este último invariante choca de frente con el RPC de Pi.

### Frontend

`ChatGateway` declara unas 48 operaciones en 17 namespaces (sesión, mensaje,
proyecto, worktree, modelo, agente, comando, skill, VCS, ficheros, usage,
permisos, formularios, MCP, generate, location, eventos). El adaptador
`OpencodeChatGateway.ts` son 198 líneas y `opencodePayloads.ts` 816; el dominio y
la presentación ya no importan el SDK. Eso es una base buena para un motor
alternativo, **pero el contrato sigue siendo el de opencode**: `session.stats`,
`usage.limits`, `mcp.connect`, `agent.list`, `project.list`, `worktree.create` y
`file.*` no son conceptos neutrales.

Además, el terminal del workspace usa el PTY de opencode (`TerminalGateway.ts`:
ticket efímero + WebSocket `/api/pty/...`). Sustituir el motor sin tocar el
terminal dejaría la app sin terminal o con un servidor opencode solo para eso.

### Lo que ya es independiente

Features, worktrees, GitHub/PR, preview y su selector, perfiles y persistencia son
Rust/React propios. Cualquier estrategia multi-motor debería empezar por ahí y por
el terminal, no por el adaptador de chat.

## Matriz de paridad

Leyenda: ✅ equivalente, 🟡 se puede construir, 🟠 falta o cambia de forma, ❌ no hay
equivalente.

| Capacidad usada por la app | opencode | Pi | Impacto si se usa Pi |
|---|---|---|---|
| Varias sesiones por contexto | ✅ | 🟡 SDK; ❌ RPC de una sesión por proceso | Race y features concurrentes cambian de modelo de proceso |
| Listar/renombrar/archivar/borrar sesiones | ✅ API | 🟠 renombrar/fork/clone sí; listar requiere indexar JSONL; archivar es metadato propio | Trabajo de backend y migración de historial |
| Historial y mensajes incrementales | ✅ cursores | 🟡 `get_entries`/`get_messages`, sin cursores equivalentes | Rehacer paginación y reconciliación |
| Enviar prompt / parar / cambiar modelo | ✅ | ✅ | Adaptación directa |
| Permisos interactivos en el dock | ✅ nativo | ❌ por diseño; 🟡 extensión + `extension_ui_request` | Componente de seguridad nuevo y crítico |
| Preguntas/formularios del agente | ✅ | 🟡 extensión UI | Trabajo de extensión |
| Agentes y selección de agente | ✅ | ❌ no hay agentes; 🟡 prompts/extensiones | Perfiles y UI dejan de tener equivalente directo |
| Todos / plan del agente | ✅ eventos | ❌; 🟡 extensión | Feature experimental se pierde o se reimplementa |
| MCP listar/añadir/quitar/conectar | ✅ runtime | 🟠 fichero + recarga/reinicio; sin API RPC de runtime | Inspector y MCP en caliente cambian |
| Skills y comandos | ✅ | ✅ skills y prompt templates | Mapeo de formato y allowlist |
| Plugins | ✅ JS | 🟡 extensiones TS; no son intercambiables | Perfiles con plugins no son portables |
| Coste/tokens/estadísticas | ✅ por sesión y workspace | 🟡 `get_session_stats` por sesión; agregar leyendo JSONL | Inspector rehace agregación |
| Límites de proveedor (`usage.limits`) | ✅ | ❌ no documentado | Se pierde el bloque de límites |
| Diff de sesión y ficheros | ✅ | 🟠 no hay diff de sesión; usar git diff | ChangesPanel necesitaría otra fuente |
| Árbol/lectura de ficheros | ✅ API | ❌ API; 🟡 nativo en Rust | Completar backend nativo |
| VCS/proyecto/worktree | ✅ API | ❌ API; la app ya tiene `git.rs` | Mover a Rust, mejor para desacoplar |
| Terminal PTY | ✅ | ❌ | Hace falta PTY nativo (p. ej. `portable-pty`) |
| Catálogo de modelos | ✅ | ✅ `get_available_models` | Mapear `provider/id`, variantes→thinking |
| Auth/OAuth de proveedores | ✅ | ✅ CLI/TUI (`pi auth`, login) | Integración GUI por hacer |
| Aislamiento por contexto | ✅ env + DB | ✅ `--agent-dir`, `--session-dir`, `--no-approve`, `--no-*` | Se puede replicar; hay que validar trust y extensiones |
| Servidor local con password/CORS | ✅ | ❌ no hay servidor | Se elimina superficie HTTP, pero hay que construir el puente |
| Historial compartido entre worktrees | ✅ DB por contexto | 🟠 sesiones agrupadas por cwd; se puede forzar `--session-dir` | Revisar semántica de contexto compartido |

## Medición local

Método: PSS de `/proc/<pid>/smaps_rollup`; configuración vacía, sin MCPs, sin
llamadas al modelo. opencode se consideró listo al ver "server listening"; Pi RPC
al responder a `get_state`. Espera de 4 s tras arrancar. Para el SDK se crearon
`AgentSession` con `SessionManager.inMemory()`, herramientas por defecto y
`PI_OFFLINE=1`, sin enviar ningún prompt.

| Proceso | Listo | PSS | RSS |
|---|---:|---:|---:|
| `opencode serve` 2.4.2, 0 sesiones | 0,15 s | 90 MB | 148 MB |
| `pi --mode rpc` 1.7.0, 1 sesión | 0,27 s | 68 MB | 113 MB |
| SDK Pi, proceso Node, 0 sesiones | — | 90 MB | 133 MB |
| SDK Pi, 1 sesión | — | 93 MB | 137 MB |
| SDK Pi, 3 sesiones | — | 97 MB | 141 MB |

En opencode no se pudieron crear sesiones en este entorno por la autenticación del
`serve`; por diseño todas comparten el proceso, la DB y el runtime, así que su
coste marginal debería ser bajo. No lo doy como medido.

Lectura: **Pi RPC ahorra 22 MB por sesión, pero solo si cada sesión tiene su
proceso**. El SDK de Pi, que es la vía para varias sesiones, arranca en ~90 MB y
suma 1–2 MB por sesión: el mismo orden que un `opencode serve` con todas sus
sesiones. No hay un modo de Pi que sea a la vez multi-sesión y más ligero que
opencode; hay que elegir entre aislamiento/proceso por sesión o coste por contexto.

## Opciones

### A. Mantener opencode (recomendada ahora)

Coste: cero de migración. Riesgo: dependencia de un único motor y de sus cambios
de API. Mitigación: versión fijada, pruebas de contrato del adaptador, y el puerto
`ChatGateway` ya existente como capa anticorrupción. Si el miedo es el vendor, un
contrato neutral y pruebas contra un `opencode serve` real valen más que un cambio
de motor.

### B. Sustituir opencode por Pi

No es "cambiar un binario": hay que sustituir el servidor, el modelo de sesiones,
la config, los permisos, los agentes, el runtime MCP, el PTY, los ficheros/VCS y
el catálogo de modelos. Orden de magnitud:

| Bloque | Estimación |
|---|---|
| Supervisor Pi, aislamiento y contextos | 2–3 semanas |
| Puente RPC/eventos o sidecar SDK | 4–6 semanas |
| Adaptador de chat y mapeo de mensajes | 3–4 semanas |
| Sesiones: índice, historial, archivo, export/import/fork | 3–4 semanas |
| Permisos y formularios con extensión propia | 3–5 semanas |
| Perfiles/templates → recursos Pi (agents, plugins, permisos) | 3–4 semanas |
| MCP, modelos/auth, consumo | 3–4 semanas |
| Terminal, ficheros, VCS y diff nativos | 3–4 semanas |
| Concurrencia (race/features) y migración de datos | 3–5 semanas |
| Pruebas, empaquetado y release en 3 SO | 4–6 semanas |

Total: **4–6 meses de una persona senior para acercarse a la paridad**, con
incertidumbre alta y sin contar la migración del historial existente. La
sustitución "mínima" (un workspace, una sesión, sin permisos/agentes/race/MCP
caliente/historial completo) puede estar en 6–10 semanas, pero sería otro producto.

Riesgos de producto: los perfiles actuales (agentes, plugins, permisos) no son
portables; el historial de opencode no se convierte de forma directa a JSONL de Pi;
se pierden límites de proveedor y el flujo de permisos nativo; y la app tendría que
mantener una extensión de seguridad propia.

Para que el ahorro de memoria pagara B, harían falta decenas de templates abiertos
a la vez con una sola sesión cada uno. A esa escala, suspender contextos inactivos
ahorra más (90 MB por contexto) y no exige cambiar de motor.

### C. Motor elegible (opencode o Pi) — descartada en esta conversación

No es el caso que se evalúa: se descarta elegir motor por workspace. Se deja aquí
solo como referencia de coste, porque es la opción más cara: además de B, exige un
contrato neutral y una UI por capacidades. Hoy el puerto existe, pero está modelado
sobre opencode; los `ChatServer` de cada motor no ofrecerían lo mismo y la
presentación tendría que ocultar o degradar bloques (permisos, agentes, todos,
límites, MCP caliente, diff). Los perfiles dejarían de ser intercambiables y el
contexto tendría que incluir el motor en la huella.

Prerrequisitos razonables, útiles aunque al final no se añada Pi:

1. Llevar terminal, ficheros, VCS, proyecto y worktrees a Rust nativo.
2. Declarar capacidades (`supportsPermissions`, `supportsAgents`,
   `supportsUsageLimits`, `supportsMcpRuntime`, `supportsMultiSession`…) y hacer
   que la UI dependa de ellas.
3. Separar el modelo de perfil del formato de cada motor (renderers por motor).
4. Añadir pruebas de contrato por motor.

Con eso, C sigue siendo **6–9 meses** para dos motores con paridad, más
mantenimiento continuo y doble matriz de pruebas (hoy ~900 tests de frontend y 131
de Rust). Sin eso, un toggle por workspace es una promesa que la app no puede
cumplir.

### D. Pi como herramienta externa, no como motor (barata)

Exportar el perfil a un `agent-dir` de Pi (skills, prompts, MCP, `AGENTS.md`) y
ofrecer "abrir Pi en el terminal" o un botón que lanza `pi` en el workspace. No hay
chat integrado, pero valida demanda real y reutiliza el trabajo de perfiles. Coste
estimado: 1–3 semanas. Es la forma más sensata de "tener Pi" sin reescribir el
producto.

### E. ACP como capa común

`pi-acp` existe y permitiría hablar ACP en vez de RPC, pero el propio adaptador
reconoce huecos: no acepta MCPs del cliente, no hay modos tipo build/plan, no hay
directorios adicionales y no expone borrado ni navegación de ramas. ACP sirve para
editores, no para las capacidades de workspace que usa OpenTemplates. No lo
recomiendo como atajo.

## Si algún día se hace: arquitectura recomendada

La opción con menos runtime nuevo es **Rust como supervisor y Pi en `--mode rpc`
por sesión activa**:

- Rust mantiene un proceso Pi por sesión abierta, con `--agent-dir` y
  `--session-dir` del contexto, `--no-approve` y recursos cargados explícitamente
  (`--extension`, `--skill`, `--prompt-template`, `--mcp`).
- Rust traduce los registros JSONL de Pi a eventos de la app (Tauri events), y el
  adaptador implementa `ChatGateway` contra comandos Tauri en vez de HTTP/SSE.
- Se acepta un proceso por sesión; solo se mantienen vivas las sesiones visibles.
  Con ello, race y features pasan de "un servidor con N sesiones" a "N procesos",
  que es justo el invariante que hoy se evita.
- Alternativa si la concurrencia pesa más: un sidecar Node con el SDK de Pi que
  aloje varias `AgentSession` y exponga un servidor local. Conserva el modelo de
  multi-sesión, pero añade Node al release, un servicio que mantener y otro
  perímetro de seguridad.

En ambos casos hace falta:

- Una extensión propia de permisos que convierta `tool_call` en una decisión del
  dock y responda por `extension_ui_request`; sin ella, Pi ejecuta todo por
  defecto y se pierde una garantía del producto.
- Un índice de sesiones leyendo los JSONL (id, nombre, cwd, fechas, coste), porque
  RPC no lista sesiones.
- Renderer de perfiles por motor; los `agents`, `plugins` y `permissions` de
  opencode no tienen traducción 1:1.
- PTY, ficheros, VCS y diff nativos en Rust, o el motor seguiría siendo la única
  fuente de esas capacidades.
- Empaquetado: o se exige Pi instalado (como hoy opencode), o se bundelea Node +
  Pi; el instalador de Pi ya gestiona su Node, pero eso no resuelve el sidecar.

## Spike propuesto (2 semanas, sin compromiso)

Objetivo: medir la brecha real, no estimarla. Un vertical con un workspace y una
sesión:

1. Lanzar Pi RPC aislado, enviar prompt, recibir streaming, tool calls, abort y
   coste; reconectar tras reinicio.
2. Cargar una extensión de permisos y responder allow/deny desde una UI mínima;
   comprobar timeout y cancelación.
3. Medir 3 sesiones concurrentes (una carrera) con RPC por proceso y, si hace
   falta, con un sidecar SDK; PSS, latencia y estabilidad.
4. Convertir un perfil real (agentes, comandos, plugins, skills, MCP, permisos) a
   recursos Pi y documentar qué se pierde.
5. Listar sesiones desde JSONL, abrir una, exportar/fork; probar `get_session_stats`
   y el catálogo de modelos/auth.

Criterio de parada: si permisos, concurrencia o historial exigen más de lo que el
spike puede resolver sin tocar el dominio, no se sigue. Criterio de avance: el
vertical cubre prompt/stream/abort/permisos/coste y el equipo acepta el cambio de
modelo de proceso.

## Criterio de decisión

Elegir Pi como motor solo si se cumple alguna de estas condiciones:

- el producto quiere ser Pi-first (extensiones, terminal, "hazlo tuyo") y acepta
  construir las capacidades de workspace que hoy delega;
- la dependencia de opencode se considera un riesgo de negocio y se está dispuesto
  a pagar meses de migración y mantenimiento doble;
- hay usuarios concretos que piden Pi y el coste se recupera con producto, no solo
  con preferencia técnica.

No elegirlo por los 22 MB o por el arranque: en el escenario real de varios
contextos y MCPs el ahorro es decenas de MB, no cientos, y el coste de la
reescritura es de meses. Para el producto actual, la decisión razonable es mantener
opencode, invertir en el contrato neutral y, si se quiere probar Pi, empezar por la
opción D o por el spike.

## Fuentes

Locales:

- `docs/handoff.md` — invariantes y pendientes.
- `docs/eleccion-stack.md` — consumo medido de la UI y de opencode.
- `docs/analisis-openchamber-opencode-desktop.md` — qué se construyó sobre la API
  de opencode.
- `src/domain/repositories/ChatGateway.ts`, `src/data/OpencodeChatGateway.ts`,
  `src/data/TerminalGateway.ts`.
- `src-tauri/src/server.rs`, `runner.rs`, `context.rs`, `config.rs`, `library.rs`.

Pi:

- <https://pi.dev/docs/latest/cli-integration>
- <https://pi.dev/docs/latest/rpc-commands>
- <https://pi.dev/docs/latest/rpc-extension-ui>
- <https://pi.dev/docs/latest/sdk>
- <https://pi.dev/docs/latest/configuration>
- <https://pi.dev/docs/latest/mcp>
- <https://pi.dev/docs/latest/security>
- <https://pi.dev/docs/latest/sessions>
