# Handoff — estado actual de OpenTemplates

Aplicación de escritorio (Tauri v2 + React/TypeScript) para lanzar y coordinar
sesiones de [opencode](https://opencode.ai) por contexto y workspace. Un contexto
agrupa la configuración que opencode carga al arrancar (MCPs, skills, plugins e
instrucciones) y sirve a todos los workspaces que producen la misma huella; los
perfiles definen esa configuración por sesión.

Última actualización: 2026-12-29: rama `feature/handoff-modelos-agentes` con
handoff manual entre modelos/agentes, política de modelos por agente/fase con
escalada y delegación acotada entre sesiones del mismo worktree. En `develop` la
entrega anterior es el cierre de los bloques P0–P3 de la auditoría de refactor
del 2026-12-24 (seguridad, cohesión, rendimiento y tests); antes, el visor de
logs de sesión (`experimental.session.log`) y la caché condicional ETag/304,
`@opencode/client` 2.6.7, la exportación Markdown y el editor de perfiles con
pestañas. La verificación manual anterior está en **PASS** (V-WAY, V-SEL,
V-ARCH, V-PROF, V-KEY, V-TODO, V-GH-01, V-FEAT-01, V-GH-02, V-GC-01 y
V-RACE-01); V-SUSP-01, los logs, el ETag/304 y los flujos nuevos de handoff,
política y delegación contra opencode 2.6.x quedan como escenarios manuales
nuevos. Versión `0.2.4`.

Este documento contiene **solo lo vigente**. La cronología de entregas está en
[`historial-entregas.md`](historial-entregas.md); el cierre del plan de paridad y
lo que queda de verdad, en [`estado-plan-paridad.md`](estado-plan-paridad.md); el
índice de toda la documentación, en [`README.md`](README.md).

## Estado por áreas

### Contextos y perfiles

- La **huella de contexto** (SHA-256, versión 1) resume la carpeta del worktree,
  la base congelada (MCPs, skills, plugins) y el `AGENTS.md` combinado. El modelo y
  el recorte por agente **no** entran: se eligen por sesión y se recargan en
  caliente.
- Un único `opencode serve` por **worktree**: la huella incluye su carpeta, así que
  los roles del mismo worktree comparten servidor y DB, y otro worktree tiene el
  suyo. Cada contexto vive en `<appdata>/contexts/<huella>/` con
  `xdg/opencode/opencode.json`, `xdg/opencode/AGENTS.md`, `opencode.db`,
  `profile.lock.json`, `context.json` (raíz y workspaces) y `logs/server.log`. El
  `auth.json` es compartido: un login sirve para todos los contextos.
- Los **perfiles** (antes templates) son presets de rol: agentes, skills, MCPs,
  comandos, plugins, modelo y `agentFilters` por agente. Al crear el worktree
  siembran su base; después, elegir otro perfil en una sesión solo suma sus
  agentes y filtros, sin cambiar la base ni abrir otro servidor. Persisten en
  `profiles.json` y `profiles/<id>/` (`profile.json`, `AGENTS.md` y assets). La
  migración lee `templates.json`, `templates/` y `template.lock.json` como fallback
  y reescribe el formato nuevo; también migra el directorio legado
  `com.alukard.openconf` y las preferencias `openconf:`.
- **Editor de perfiles**: Ajustes → Perfiles lista tarjetas con el resumen del
  perfil; crear o editar abre un modal con pestañas Base (nombre, descripción,
  revisión calculada solo de lectura y Code Mode), AGENTS.md, Modelos, Skills,
  Plugins, MCPs y Agentes (al final). El id interno no se muestra. La pestaña
  AGENTS.md muestra y edita el fichero global real de la máquina y el del repo
  asignado (selector si hay varios); las capas propias del perfil quedan en un
  desplegable. Cada pestaña de catálogo escanea sus fuentes e instala
  skills/MCPs al marcarlos; los plugins del catálogo viajan como
  `pluginPackages` en el perfil sin tocar la config global.
- **Descubrimiento de modelos en proveedores propios**: cada perfil admite
  `providerDiscovery` (proveedor → `openai`/`openrouter`/`litellm`), editable en
  Biblioteca → Perfiles → Modelos → «Descubrimiento de modelos». La lista sale de
  los ids de `providers` de la config global (`list_provider_ids`); el mapa se
  congela en `profile.lock.json` y `render_config` inyecta
  `providers.<id>.discovery.format` conservando el resto del proveedor y su
  `discovery.path`. Si el proveedor ya no existe en la config global, avisa y no
  lo inventa. Cambia la huella del contexto, así que un workspace existente debe
  actualizar su base para estrenarlo. Campo opcional, omitido al serializar vacío
  para no invalidar perfiles ni locks anteriores.
- **Perfiles por repo y subperfiles**: `Repo.profileId` elige el perfil que fija
  la base de todos sus worktrees (catálogo + AGENTS.md + agentes). Cada
  `FeatureTarget` lleva `subprofileId`: un subperfil solo añade su capa AGENTS.md.
  Guardar un perfil incrementa su revisión; `profile.lock.json` congela la
  revisión y el subperfil usados. Los worktrees activos ofrecen «Actualizar
  ahora» (contexto nuevo, copia de DB y reinicio de su servidor) y los inactivos
  quedan pendientes y avisan al abrirse. No hay reaplicación en masa. La cabecera
  del workspace elige **agente**, no perfil.
- El workspace congela la base de su worktree en `profile.lock.json`. Se puede
  cambiar de rol desde la cabecera: `start_profile` suma ese perfil a la base,
  recarga la config y reutiliza el servidor. Varias sesiones del mismo worktree
  comparten el historial del contexto; el modelo y el agente siguen siendo de cada
  sesión.
- **Recorte por agente**: `agentFilters` escribe reglas `deny` de skill y
  `<server>_*` en la config del contexto. El MCP sigue conectado en la base, pero
  el modelo del rol no ve sus tools. Se edita en Biblioteca → Perfiles → «Qué ve
  cada agente» y no cambia la huella.
- **Instrucciones del worktree**: `profile.lock.json.agents_md` se pinta como capa
  propia del AGENTS.md combinado (global real → capa global del perfil → worktree →
  checkout → repo → subperfil → issue). Se editan en Ajustes → Perfil →
  «Instrucciones del worktree»; al guardarlas cambia la huella y la DB se copia al
  contexto nuevo.
- **Reglas AGENTS.md por capas**: el perfil añade `profiles/<id>/GLOBAL.md` como
  capa global propia (Biblioteca → Perfiles → «AGENTS.md global de la plantilla»),
  sin tocar el AGENTS.md global del usuario. La feature suma capas propias en
  global, repo principal y cada target («Reglas de la plantilla»), guardadas en
  `globalInstructions` y en `instructions` de raíz/target. Todas se escriben en el
  AGENTS.md combinado del worktree; nunca en los ficheros del checkout, así que el
  resto del equipo no las ve.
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
  sus worktrees y lo ejecuta con un coordinador y un runner por worktree.
- Las **sesiones por step** resuelven perfil y agente por tipo de paso
  (`coordinate`, `recon`, `plan`, `implement`, `verify`, `integrate`), con la
  elección explícita por delante del `profileId` guardado y del perfil cuyo id o
  nombre coincide. El usuario confirma terminar y aprobar cada step; el avance no
  es automático.
- Hay una **base por worktree**: la raíz (coordinador y pasos sin target) y cada
  target. Los pasos del mismo target comparten contexto, lock y servidor; una
  feature con raíz y N targets abre como máximo N+1 servidores, no uno por paso ni
  por rol. `feature.instructions` es la capa común que se pinta en la base de todos
  sus worktrees y se edita en la vista de la feature.
- El alta detecta **candidatos de bootstrap** ignorados por el repo (`.env*`,
  `.npmrc`, `.tool-versions`, overrides…) y puede elegir **issues de GitHub** con
  `gh issue list` en el cwd del repo.
- El **multi-run** lanza la misma petición en varias sesiones sobre worktrees
  distintos y permite comparar; `git_merge_worktree` fusiona la ganadora
  aplicando un parche desde el ancestro común, sin crear commits ni ramas, y
  devuelve `conflict` sin escribir si no encaja.

### Chat y sesiones

- Lista de sesiones por workspace con búsqueda, renombrar, archivar/desarchivar
  (sin borrar) y borrar; se recuerda la activa. El historial vive en el
  `OPENCODE_DB` del contexto.
- Chat con streaming, dock de permisos y preguntas sobre el composer, comandos
  `/` y skills invocables, notificaciones nativas (solo sin foco y con throttle) y
  export/import/fork de sesión con comandos Tauri para leer y escribir el JSON;
  la paleta añade «Exportar la sesión como Markdown» (`.md` saneado, con usuario,
  agente, razonamiento y herramientas) y el diálogo nativo filtra por extensión.
- **Objetivos de sesión** con `generate.decisions` (`continue`/`done`/`blocked`) y
  guardas duras de turnos y estado; no se usan heurísticas de texto.
- **Handoff manual** (`HandoffDialog`, botón en el composer): elige modelo y
  agente destino, con nota estructurada opcional; aplica `switchModel`/
  `switchAgent` reales, actualiza la selección/preferencias y envía el prompt de
  traspaso con objetivo de sesión y nota. Se bloquea con turno en curso, revert
  marcado o inbox pendiente.
- **Política de modelos** (`ProfileManifest.modelPolicy`, pestaña Modelos del
  editor): modelo por tipo de paso (`steps`), por agente (`agents`) y modelo de
  escalada (`escalation`). Precedencia al lanzar un paso: `steps[step]` >
  `agents[agent]` > modelo del servidor; no entra en la huella ni en la config
  de opencode. En el chat, cambiar de agente aplica su modelo si está en el
  catálogo; el handoff ofrece «Escalar a …» con el modelo de escalada. Los
  perfiles antiguos sin `modelPolicy` cargan igual.
- **Delegación acotada** (`DelegateDialog`, `DelegationsPanel`,
  `useChatDelegations`): crea una sesión hija en el mismo servidor/worktree con
  `parentID` y metadata `opentemplates.delegation`, agente/modelo destino y
  contrato explícito (tarea, contexto opcional, criterio de aceptación y
  presupuesto USD opcional). Límites: profundidad máxima 2 y 3
  delegaciones activas por workspace. Sigue a la hija por SSE
  (`session.idle`/`execution.*`, `session.usage.updated`), interrumpe si supera
  el presupuesto, persiste por workspace, reconcilia al montar si la app se
  cerró con una hija activa y devuelve el resultado al padre una sola vez
  (`delivery: "queue"`), con reintento manual si falla la entrega. Cancelar
  interrumpe la hija sin avisar al padre.
- **Pill de todos** del agente con el flag experimental `experimental.todo` por
  workspace, apagado por defecto. Reconstruye el progreso del stream
  (`session.tool.input.started` + `session.tool.called`/`success`) y usa el
  historial persistido como respaldo.
- **Code Mode** (`execute`) lo aporta opencode v2 y la config generada no lo
  apaga; el chat ya pinta la fila con código, llamadas anidadas y resultado, y
  el perfil permite apagarlo o listar las tools de un MCP directamente
  (`directMcps`). Las tools de fichero y shell siguen siendo directas por
  defecto; Ajustes → Experimental → «Code Mode completo» activa
  `experimental.full_codemode` por workspace para meterlas en `execute`. Falta
  verificarlo en una sesión real con una part `execute`; plan y evidencia en
  [`analisis-code-mode-2026-12-06.md`](analisis-code-mode-2026-12-06.md).
- **Panel de media con `session_asset`**: flag opt-in por workspace
  `experimental_session_asset` (`experimental.session_asset: true` en la config
  generada; Ajustes → Experimental → «Assets de sesión»). Con el flag apagado el
  puerto no hace ninguna petición y la pestaña «Media» explica cómo activarlo.
  Con el flag activo lista `experimental.session.asset` de la sesión con
  paginación por cursor, filtros por tipo y `counts`, agrupa por imagen/vídeo/
  audio/documento y refresca con los eventos `session.asset.added/updated/removed`
  del stream (sin sondear). La imagen muestra miniatura y ampliación, los
  documentos su texto y vídeo/audio se abren bajo demanda.
- **Spike SDK `session_asset` (2026-12-24, `@opencode/client` 2.6.7; sin
  servidor 2.6.x real en la máquina)**: `sdk.experimental.session.asset(input)`
  llama a `GET /api/experimental/session/{sessionID}/asset` con `type[]`,
  `order`, `counts`, `source`, `messageID`, `distinct`, `limit` y `cursor`, y
  devuelve `{ data: SessionAssetInfo[], cursor: { next? }, counts? }` (counts por
  `image`/`video`/`audio`/`document`). `SessionAssetInfo` trae `id`, `sessionID`,
  `messageID`, `type`, `mime`, `name?`, `key`, `blobID?`, `path?`, `bytes?`,
  `size?` (`width`/`height`), `durationMs?`, `text?`, `source` y `time
  {created,updated}`. El contenido se obtiene por `blobID` con
  `sdk.experimental.blob.content({ blobID })` (`GET
  /api/experimental/blob/{blobID}/content`, binario); `media.get({ hash })`
  existe pero el asset no expone `hash`, y `path`/`text` quedan como metadatos.
  Queda pendiente validar en manual contra `opencode serve` 2.6.x que el índice
  devuelve `blobID` para imágenes generadas/adjuntas y que el flag es solo del
  índice y no de `blob.content`.

### Caché condicional de catálogos

- `createChatGateway` envuelve `fetch` con `createCatalogEtagFetch` para los GET
  de `/api/config`, `/api/config/shell`, `/api/model`, `/api/provider`,
  `/api/agent`, `/api/skill`, `/api/project` y `/api/location`. La caché en
  memoria (64 entradas, desalojo de la más antigua) se separa por URL y
  credenciales, guarda cuerpo + ETag + cabeceras relevantes y reenvía
  `If-None-Match`; ante un 304 reconstruye una `Response` 200 con el cuerpo
  cacheado.
- No cachea errores, respuestas sin ETag, streams (`/api/event`), peticiones
  no-GET, otros orígenes ni credenciales distintas. Pendiente de verificación
  manual contra `opencode serve` 2.6.x (la máquina tiene v2.4.5).

### Inspector, git y PR

- Inspector y paneles del workspace en un riel vertical a la derecha: Resumen,
  Contexto, Cambios, Ficheros, Logs, Media, Terminal y Vista. Un único panel
  abierto a la izquierda del riel; terminal y vista ya no se abren como docks
  inferiores. La terminal se autoinicia al abrir su panel si no hay ninguna viva.
- Inspector con pestañas de consumo (`session.stats`, rangos, desglose por modelo
  y presupuesto), estado de git, diff, ficheros, MCPs y recursos.
- **Contexto de sesión**: pestaña «Contexto» con
  `experimental.session.contextUsage` (ventana medido/límite, marca del trigger
  de compactación, aviso al acercarse o alcanzarlo, buckets con top items,
  caché, compactaciones, pasos y media) y, bajo demanda, el prompt crudo con
  `experimental.session.contextRaw` agrupado por slot/rol y con los textos
  recortados a 2.000 caracteres. Si el servidor no expone el endpoint (antiguo o
  error), el inspector muestra el aviso y sigue funcionando. Pendiente de
  verificación manual contra `opencode serve` 2.6.x (la máquina tiene v2.4.5).
- Pestaña **Logs** en el riel del workspace: sigue `experimental.session.log` de
  la sesión activa con `follow`, botón Pausar/Seguir/Reconectar manual,
  `AbortController` al desmontar, pausar o cambiar de sesión, ring buffer de 500
  líneas y estados vacío/error legibles; sin reconexiones automáticas. El
  estrechado de `SessionLogItem` vive en `data/opencodePayloads.ts`
  (`toSessionLogLine`) y el estado puro en `domain/chat/logs.ts`. Pendiente de
  validar contra un `opencode serve` 2.6.x real (la máquina tiene v2.4.5).
- Flujo git sobre el panel de cambios: stage selectivo, commit asistido (mensaje
  generado del diff staged), push y tarjeta de PR con `gh`. La tarjeta permite
  editar base, título, cuerpo y borrador, ver checks, revisiones y comentarios, y
  enviar al agente un resumen recortado. Las guardas impiden `--force` y
  `--no-verify`; un hook fallido detiene la operación.
- La tarjeta de PR se validó con dobles y `gh` simulado, y con una PR real en el
  repo desechable durante el V-GH-02 (2026-12-01).

### Preview

- Panel derecho por workspace con URL o puerto, selector de dispositivos, sondeo,
  «Reintentar» y envío del contexto al agente. Solo se embeben servidores locales:
  la CSP acota `frame-src` a `localhost`/`127.0.0.1` y el iframe no recibe IPC de
  Tauri.
- El **selector de elemento** (fase 1) usa un proxy propio loopback que inyecta
  script en la página; valida el `postMessage`, restaura con Escape y no cambia
  CSP ni capabilities. La fase 2 (screenshot, consola y HMR por WebSocket) no está
  autorizada.
- **Ancho completo**: el dock tiene un toggle persistente por workspace
  (`opentemplates:preview-fullwidth:<workspaceId>`) que hace que el iframe ocupe
  todo el ancho del panel (sin padding ni marco) en lugar del tamaño de
  dispositivo; elegir un dispositivo lo desactiva. No cambia CSP ni sandbox.
- **HTML inline local**: no implementado. El preview actual solo embebe URLs
  `http(s)` de loopback con iframe + sondeo; un fichero HTML local exigiría un
  comando Tauri nuevo para leerlo y servirlo aislado (p. ej. un servidor loopback
  dedicado con allowlist de rutas, límites y ticket) o inyectarlo en la app
  (`srcdoc`/innerHTML), lo que heredaría el origen/CSP de Tauri y obligaría a
  relajar `script-src`/`style-src` o exponer IPC. Se pospone hasta tener ese
  servidor local; no se relaja CSP ni el aislamiento.

### Ajustes, atajos y temas

- Ajustes unificados en un diálogo con navegación lateral. Los modales usan un
  componente común sobre Base UI Dialog; las confirmaciones también son modales
  de la app (no `window.confirm`).
- Paleta de comandos con `Ctrl/Cmd+K` y catálogo declarativo de acciones; editor
  de atajos por usuario con detección de conflictos, acciones reservadas,
  «Sustituir», «Asignar Esc» y restaurar por defecto. Se persiste en
  `opentemplates:shortcuts` y no rompe la escritura en campos de texto. Ajustes →
  Comandos lista el catálogo y abre la paleta; Parar y Eliminar workspace también
  están ahí y se les puede asignar atajo.
- Tipografía en Apariencia: familia de interfaz y código, escala de interfaz y
  chat, grosor y tamaños de terminal y código. Se guarda en
  `opentemplates:typography` y se aplica al momento; el CSS usa `rem`.
- Temas claro, oscuro y Pitch Black con tokens de tema. Notificaciones y flags
  experimentales se configuran en Ajustes; `experimental.todo` es por workspace.
- La entrada **Arena** (antes Carrera) vive en el pie de la barra lateral, encima
  de Ajustes; el menú contextual del workspace agrupa las acciones de ciclo de
  vida.

### Catálogo de skills

- Ajustes → Biblioteca → «Catálogo de skills». Lista las fuentes Git de por
  defecto (`openai/plugins` con subcarpeta `plugins`, `anthropics/skills` y
  `cloudflare/skills`) y las que añade el usuario con nombre, repo y subcarpeta
  opcional. «Restaurar» vuelve a las de por defecto y «Quitar» elimina una fuente
  sin tocar las skills ya instaladas.
- `openai/skills` salió de las fuentes por defecto porque está deprecado: sus
  skills viven ahora dentro de plugins (`plugins/<plugin>/skills/<skill>`, 511
  con ids únicos). Al abrir el catálogo, un store v1 cambia esa fuente por la de
  plugins en el mismo sitio; las fuentes propias no se tocan. `cloudflare/skills`
  se queda aunque `plugins/cloudflare` repita 6 nombres: el repo del fabricante
  trae 25 skills frente a las 9 del paquete.
- El escaneo se pide explícitamente y clona en superficial
  (`--depth 1 --single-branch --no-tags --recurse-submodules=no`, timeout 120 s)
  a un temporal; busca `SKILL.md` hasta 4 niveles y lee `name`/`description` del
  frontmatter. Sin frontmatter usa el nombre de la carpeta. No hay caché: cada
  escaneo o instalación vuelve a clonar.
- La instalación copia la carpeta a `~/.config/opencode/skills/<id>` con política
  `skip`/`overwrite`; si ya existe se pregunta antes de sobrescribir. Rechaza
  rutas absolutas, `..`, enlaces simbólicos y ficheros fuera de la skill; limita
  a 8 MB y 500 ficheros. Nunca ejecuta contenido del repo. Al terminar se
  recarga la biblioteca para que la skill aparezca sin reiniciar.
- Las fuentes persisten en `<appdata>/skill-catalogs.json`; la primera lectura
  siembra las de por defecto. El listado por defecto vive solo en Rust para no
  duplicar la fuente de verdad. MCPs, plugins y extensiones quedan fuera de este
  catálogo.

### Catálogo de MCPs

- Ajustes → Biblioteca → «Catálogo de MCPs». La fuente integrada viene
  empaquetada en Rust (`mcp_catalog_default.json`): `context7`, `deepwiki` y
  `playwright` más 19 servidores remotos de `openai/plugins` (Atlassian Rovo,
  Canva, ClickUp, Cloudflare, Consensus, Datadog, Dropbox, Figma, Granola,
  Higgsfield, Linear, monday.com, Notion, PostHog, Sentry, Stack Overflow,
  Stripe, Supabase y Vercel). Las fuentes añadidas son URLs a un JSON
  `{ version: 1, mcps: [...] }` con nombre opcional. «Restaurar» vuelve a la
  fuente integrada y «Quitar» elimina una fuente sin tocar los MCPs ya
  instalados.
- De `openai/plugins` se copian solo los servidores `http`, traducidos a
  `type: "remote"`; los locales (`command` apuntando a `./mcp/*` dentro del
  plugin) no sobreviven sin la carpeta del plugin. Quedan fuera GitHub (su URL
  es la de Copilot y su cliente OAuth es el de Codex), Google (Gmail, Calendar y
  Drive piden un cliente OAuth propio), Slack, Airtable, Shopify y Zoom, que en
  el repo llevan un `client_id` ya registrado por Codex y sin él no conectan.
  Los añadidos van sin token: la OAuth la resuelve opencode al conectar.
- El escaneo se pide explícitamente. La fuente integrada no toca la red; una URL
  se descarga con timeout de 15 s y límite de 1 MB, y el JSON se valida sin
  duplicados. Cada entrada declara `id` de servidor, nombre, descripción,
  homepage, categorías, auth y la config final (`type: "remote"` con `url` o
  `type: "local"` con `command`).
- Instalar fusiona el servidor en `mcp` de la config global de opencode: respeta
  `mcp.servers`, un `mcp` que ya sea mapa directo, o crea `{ "servers": {} }` si
  no existe. Auth soportada: `none` y `token` por header (`headers[header] =
  prefix + token`); OAuth queda fuera de este corte. La política
  `skip`/`overwrite` pregunta antes de pisar un servidor existente y devuelve el
  resultado por entrada.
- Si la config global es `opencode.jsonc`, antes de reescribirla se guarda
  `<ruta>.bak` y se avisa de que se pierden comentarios y formato. Un JSON
  inválido no se pisa: el comando devuelve error y deja el fichero intacto.
- Las fuentes persisten en `<appdata>/mcp-catalog-sources.json`; la primera
  lectura siembra la integrada. Tras instalar se recarga la biblioteca. El
  contexto del workspace incluye los MCPs en su huella, así que la UI ofrece
  «Reiniciar workspace» (stop + start) cuando hay uno activo; si no lo hay, solo
  avisa de que se cargarán al arrancar el siguiente.

### Catálogo de plugins

- Ajustes → Biblioteca → «Catálogo de plugins». La fuente integrada viene
  empaquetada en Rust (`opencode-notify`, `opencode-wakatime`,
  `opencode-helicone-session`); las fuentes añadidas son URLs a un JSON
  `{ version: 1, plugins: [...] }` con nombre opcional. «Restaurar» vuelve a la
  integrada y «Quitar» elimina una fuente sin tocar los plugins instalados.
- El escaneo se pide explícitamente. La fuente integrada no toca la red; una URL
  se descarga con timeout de 15 s y límite de 1 MB. Cada entrada declara `id`,
  nombre, descripción, `package` (npm, scoped, con versión o target git),
  homepage y categorías. Se validan ids y package specs, y se rechazan
  duplicados.
- Instalar añade el package spec a `plugins` de la config global de opencode; la
  app no descarga ni ejecuta el código, opencode resuelve y cachea el paquete al
  arrancar. La UI avisa de que los plugins ejecutan código de terceros. La
  política `skip`/`overwrite` distingue strings y entradas `{ "package": ... }`
  ya existentes, y devuelve el resultado por entrada.
- La config materializada del workspace usa la clave `plugins` de opencode v2
  (no la legada `plugin`), tanto para los plugins del perfil como para los
  instalados globalmente.
- Si la config global es `opencode.jsonc`, antes de reescribirla se guarda
  `<ruta>.bak` y se avisa de que se pierden comentarios y formato. Un JSON
  inválido no se pisa: el comando devuelve error y deja el fichero intacto.
- Las fuentes persisten en `<appdata>/plugin-catalog-sources.json`; la primera
  lectura siembra la integrada. Tras instalar se recarga la biblioteca y se
  ofrece reiniciar el workspace activo (stop + start) porque los plugins forman
  parte de la base del contexto; si no hay workspace activo, solo avisa.

### Plataforma, release y seguridad

- Tauri 2.13.0, Rust estable (1.100.1 en la auditoría), opencode v2 (servidor
  probado con v2.5.1; cliente `@opencode/client` 2.6.7), Node.js 26 LTS y pnpm
  12.29.0 (`packageManager`). En Linux hacen falta
  `webkit2gtk-4.1` y, para los diálogos, `xdg-desktop-portal` con un backend
  GNOME/KDE.
- Release con `release-please` + `tauri-action` y updater al arrancar; seguimos en
  `0.x` a propósito. Detalles, secretos y cómo probar una release en
  [`releases.md`](releases.md).
- Auditoría de seguridad y dependencias de 2026-11-29:
  [`auditoria-seguridad-2026-11-29.md`](auditoria-seguridad-2026-11-29.md)
  (`cargo audit` 0 vulnerabilidades, 4 crates *unmaintained* sin fix;
  `pnpm audit` 0). El modelo de confianza, la CSP y lo que depende de una persona
  están en [`seguridad.md`](seguridad.md) y [`../SECURITY.md`](../SECURITY.md).
- Auditoría de refactor de 2026-12-24:
  [`auditoria-refactor-2026-12-24.md`](auditoria-refactor-2026-12-24.md).
  Ejecutados los bloques P0 (seguridad), P1 (cohesión), P2 (rendimiento) y P3
  (cobertura y gate en CI); cobertura frontend 86,7 % statements / 79,8 %
  branches y umbrales en `vitest.config.ts` (83/76/83/85).

## Invariantes verificados (no romper)

- Un proceso `opencode serve` por **huella de contexto** (no por workspace):
  - `XDG_CONFIG_HOME=<appdata>/contexts/<huella>/xdg`
  - `OPENCODE_DB=<appdata>/contexts/<huella>/opencode.db`
  - `OPENCODE_DISABLE_PROJECT_CONFIG=1`
  - `OPENCODE_SERVER_PASSWORD` aleatoria y puerto libre.
  - Data dir compartido: `auth.json` compartido, un login para todos.
  - La huella cubre carpeta del worktree + base renderizada + `AGENTS.md`
    combinado. Sesiones y roles del mismo worktree comparten servidor y DB; otro
    worktree, otro contexto.
- CORS: pasar `http://localhost:1420`, `http://tauri.localhost`,
  `https://tauri.localhost`, `tauri://localhost`.
- CSP: el preview necesita `frame-src http://localhost:* http://127.0.0.1:*`; la
  URL es configurable en puerto y ruta, pero solo se embeben servidores locales.
  El iframe es de otro origen, no recibe IPC de Tauri y no se puede inspeccionar
  desde el webview padre.
- **Skills**: el descubrimiento NO respeta `XDG_CONFIG_HOME`; se descubren las de
  `~/.config/opencode/skills`, `~/.claude/skills`, `~/.agents/skills` y las del
  proyecto. El aislamiento real es la allowlist de `permissions`: `deny *` +
  `allow` por ID + `deny` explícito de las no seleccionadas. El catálogo instala
  en `~/.config/opencode/skills/<id>` para que el refuerzo aparezca en la
  biblioteca global.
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
- El perfil del repo está congelado en `profile.lock.json` por worktree; guardar
  el perfil solo incrementa su revisión. Actualizar la base es explícito por
  worktree (`update_workspace_profile` / `update_feature_target_profile`), nunca
  en masa.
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
- El perfil pertenece al repo y el subperfil al target; la sesión elige agente y
  brief, con un servidor por worktree. Ver
  [`modelo-templates-repos.md`](modelo-templates-repos.md).
- El motor es opencode. Pi se evaluó el 2026-11-30 y no compensa sustituirlo
  ahora; los análisis quedaron en `docs/archivo/` y las condiciones para revisarlo
  están en [`decision-motor-pi-2026-12-02.md`](decision-motor-pi-2026-12-02.md).

## Pendientes reales

1. **Release**: decidir cuándo salir de `0.x` y probar el pipeline completo
   (`releases.md`). La versión actual es `0.2.2`.
2. **Mantenimiento de dependencias**: repetir `cargo audit`/`pnpm audit` y revisar
   los 4 crates *unmaintained*. Los majors ya están cerrados: `@opencode/client`
   2.6.7, `sha2` 0.11.2 + `rollup-plugin-visualizer` 7.3.0 y npm 100%
   exact-pinned. Mantenimiento del 2026-12-07: pnpm 12.26.0 (lockfile con
   documento de entorno), `@tauri-apps/plugin-dialog` 2.9.0, parches de
   Vite/oxlint/oxfmt y `actions/setup-node` v7.2.0; `github/codeql-action`
   v4.39.7 ya entra (cooldown vencido). Se retienen 13 crates de Cargo con
   menos de 3 días. Mantenimiento del 2026-12-18: Node 26.15.0 en CI, pnpm
   12.29.0, `@opencode/client` 2.5.1 y parches de Vite, jsdom, oxlint, oxfmt,
   `@tauri-apps/cli`, `@testing-library/user-event` y `@types/react`; se
   retienen las versiones publicadas hace menos de 3 días. Dependabot/GHAS y
   los tokens dependen de una persona (`seguridad.md` §«Depende de una
   persona»).
3. **Verificación manual de la suspensión** (V-SUSP-01) y, si se pide, GC
   automático. La suspensión está entregada; el GC sigue siendo manual.
4. **Verificación manual del inspector de contexto** contra `opencode serve`
   2.6.x: `contextUsage` y `contextRaw` con sesión real; la máquina tiene v2.4.5
   y la entrega solo se verificó con tests y fakes.
5. **Verificación manual de logs** contra `opencode serve` 2.6.x
   (`experimental.session.log` con `follow` y `after`); la máquina tiene v2.4.5
   y los tests cubren dominio, adaptador con async iterable falso, hook y UI.
6. **Verificación manual de media** contra `opencode serve` 2.6.x con
   `experimental.session_asset` activo: assets reales con `blobID`, descarga
   por `blob.content` y refresco por eventos; la máquina tiene v2.4.5.
7. **Huecos de producto conscientes**: OAuth de MCPs remotos desde la UI y
   empaquetar opencode como sidecar. Los catálogos entregan skills con
   fuentes Git, MCPs con fuentes JSON e instalación `none`/`token`, y plugins con
   fuentes JSON e instalación de package specs. No se añade catálogo por API HTTP.
   Fuera de alcance: tareas programadas (#16), acceso remoto y móvil, voz,
   walkthrough del diff y marketplace de templates.
5. **Verificación manual con opencode 2.6.x**: probar contra `opencode serve`
   v2.6.x el descubrimiento de modelos de `providers.<id>.discovery`
   (`openai`/`openrouter`/`litellm`) desde Ajustes → Perfiles → Modelos y
   comprobar que el catálogo del chat lista los modelos descubiertos. La máquina
   de desarrollo tiene v2.4.5; los tests cubren render, lock, comando de ids y
   UI con fakes.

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

Última puerta registrada (2026-12-24):
`pnpm check` y `pnpm build` en verde con `pnpm check:bundle` dentro del
presupuesto. Sin cambios en Rust en estas entregas; la última puerta de Rust fue
`cargo test --locked` 188 pasan + 3 ignorados y `cargo clippy --all-targets
--locked -- -D warnings` limpio. `pnpm audit` y `cargo audit` sin
vulnerabilidades (4 crates *unmaintained* sin fix); `pnpm analyze` se comprobó
en el mantenimiento del 2026-11-30 con `rollup-plugin-visualizer` 7.3.0. Los
escenarios que necesitan GUI y servicios reales no están cubiertos por esa
puerta: van al checklist manual, incluido V-SUSP-01, los logs y el ETag/304 con
opencode 2.6.x (la máquina tiene v2.4.5).

### Verificación manual cerrada (2026-12-02)

Rama `chore/ejecutar-verificacion` (desde `7ecf526`; [PR
#131](https://github.com/RoberPombo/OpenTemplates/pull/131)). En Linux/Wayland,
app `0.2.2` en dev y `opencode` 2.4.2, se ejecutaron los escenarios anteriores
del [checklist](verificacion-manual-paridad.md) con **PASS**, entre el
2026-11-30 y el 2026-12-02: V-WAY-00/01, V-SEL-01, V-GH-01/02, V-FEAT-01,
V-RACE-01, V-ARCH-01, V-PROF-01, V-KEY-01, V-GC-01 y V-TODO-01. Incluye una PR
real en el repo desechable y una feature end-to-end con worktrees. La suspensión
añade V-SUSP-01, pendiente de ejecutar con GUI. Fechas, plataforma y evidencia
están en el checklist; las incidencias que salieron se corrigieron en la PR
#131.

Residuo operativo: el repo desechable de GitHub sigue sin borrar porque el token
no tiene `delete_repo`.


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
