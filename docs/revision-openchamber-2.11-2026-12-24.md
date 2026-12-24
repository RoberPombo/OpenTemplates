# Revisión de novedades de OpenChamber (v2.9.1–v2.11.2)

Fecha: 2026-12-24. Base de OpenTemplates: `develop` en `0e233ad`, con
`@opencode/client` 2.6.7. OpenChamber instalada: **2.9.0** (build 2026-12-05,
`/opt/OpenChamber`). Revisadas las releases de GitHub hasta **v2.11.2**
(2026-12-22) contra los tipos del SDK 2.6.7 y los puertos/UI actuales.

Objetivo: detectar novedades que encajen con el modelo de OpenTemplates
(contextos por huella, perfiles, features con worktrees, chat por sesión,
inspector, preview, git/PR), sin reabrir lo descartado por alcance.

## Candidatas que encajan

| # | Novedad de OpenChamber | API disponible en `@opencode/client` 2.6.7 | Estado en OpenTemplates | Coste |
|---|---|---|---|---|
| 1 | Cola/steer de mensajes y edición/borrado de lo que el agente aún no ha recibido (v2.9.1, v2.10.1, v2.10.2) | `session.prompt.delivery` (`steer`/`queue`), `session.inbox.list/cancel/update`, eventos `session.inbox.*` | `useChat` bloquea el envío con `busy` y no usa `inbox` | Medio |
| 2 | Rewind de la conversación sin tocar ficheros, o con ficheros si se pide (v2.10.2) | `session.revert.stage/clear/commit` (`files?: boolean`), eventos `session.revert.*` | Solo hay fork/export/import; no hay revert | Medio |
| 3 | Nota al rechazar un permiso (v2.10.2) | `permission.reply` ya acepta `message`; el puerto `ChatGateway` también | `RequestDock` solo manda la decisión; no recoge nota | Muy bajo |
| 4 | Comandos shell visibles en el chat y salida al terminar / seguir en vivo (v2.11.1) | `session.shell`, eventos `session.shell.started/ended` con `Shell.Info` y `output.output/cursor/size/truncated` | Los eventos solo alimentan la etiqueta de actividad | Medio; validar el follow en vivo con servidor real |
| 5 | Imágenes/fuentes de contexto en el inspector (v2.11.0) | `experimental.session.asset` (ya integrado en `MediaPanel`) | Media está en su propio panel; el inspector de contexto no enlaza assets | Bajo/medio |
| 6 | Buscar ficheros desde la ventana principal (v2.10.0) | `file.find` (por nombre; `file.search` no está en los tipos 2.6.7) | No hay operación `file.find` en el gateway ni filtro rápido en Ficheros | Bajo |
| 7 | Resaltado intra-línea en el diff (v2.9.0) | No necesita API nueva | `ChangesPanel` pinta el diff línea a línea | Bajo |
| 8 | Ajustes de tipografía/chat y temas preset (v2.9.1–v2.11.1): ancho completo del chat, altura de línea, Linear Dark/Light | No necesita API nueva | Ya hay tokens, tipografía y ancho completo solo en preview | Bajo |
| 9 | Variables de entorno por proyecto/sesión (v2.9.0) | `session.environment({ variables })` | No hay ajuste de entorno por workspace | Medio; decidir si es ajuste de workspace o de perfil |

### Detalle de las tres primeras

1. **Inbox de mensajes (la que mejor encaja).** OpenChamber permite escribir y
   enviar mientras el agente trabaja, elegir si el mensaje se entrega en el
   siguiente paso (`steer`) o detrás del turno (`queue`), ver los pendientes,
   cambiar la entrega, cancelar uno o editarlo antes de que el agente lo lea.
   El SDK trae los métodos y eventos; en OpenTemplates el reducer de chat ya
   gestiona stream y turnos, pero el composer corta con `busy`. Encaja sin
   cambiar el modelo de sesión por huella: los pendientes son estado del
   servidor. Hay que confirmar contra `opencode serve` 2.6.x la semántica exacta
   de editar (cancelar + reenviar con id frente a otra operación).

2. **Revert / rewind.** El SDK separa etapa, confirmación y limpieza
   (`stage/commit/clear`) y permite conservar ficheros (`files: false`). Es
   natural en la vista de mensajes de usuario, junto a fork. Conviene empezar
   por «solo conversación» con confirmación explícita y dejar el revert con
   ficheros para una segunda fase, por el riesgo sobre cambios del worktree.

3. **Nota al rechazar un permiso.** El menor esfuerzo de toda la revisión: el
   puerto ya admite `message?` y `permiso.reply` lo transporta; solo falta un
   campo opcional en la tarjeta de `RequestDock` y su test. Aplica a rechazos
   (y opcionalmente a «permitir siempre» si se quiere).

## Valoradas y no prioritarias

- **Historial local de uso** (v2.9.1): OpenTemplates ya calcula uso por
  workspace con `session.stats` y tiene alertas de presupuesto; conservar la
  historia tras borrar sesiones sería un añadido de producto, no un hueco claro.
- **Pestañas de sesión / abrir en pestaña nueva** (v2.11.0): choca con la vista
  actual de una sesión activa por workspace; coste de UI alto para el beneficio.
- **Catch up / recap de sesión** (v2.11.0): solapa con objetivos de sesión y el
  coordinador de features; no aporta al flujo principal ahora.
- **Renombrar con IA** (v2.11.1): `generate.text` ya está disponible, pero el
  renombrado manual es suficiente; posponer.
- **Descubrimiento automático de modelos de proveedores** (v2.11.0): la config
  de opencode 2.6.7 solo admite `openai`/`openrouter`/`litellm` en
  `discovery.format`; el valor «Automático» de OpenChamber no está en el esquema
  de nuestro cliente. Revisar cuando se suba de versión de servidor.

## Descartadas por alcance o arquitectura

- **Machines / acceso remoto y móvil / páginas compartidas**: otro producto y
  rompe el aislamiento local (ya fuera de alcance).
- **Leads / Squads / Workflows / tareas programadas**: el modelo de features y
  multi-run de OpenTemplates es propio; no encaja importar el de OpenChamber.
- **Voz / dictado / conversación hands-free**: fuera de alcance.
- **Extensiones, MCP Apps interactivas, políticas enterprise, integraciones
  GitLab/Gitea/Forgejo**: fuera de alcance o sin encaje con el empaquetado local.
- **«Keep working after quit»** (v2.9.0): contrario al ciclo de vida de
  contextos con suspensión y reanudación de OpenTemplates.
- **Ventana transparente en Linux, VS Code, actualización desde sidebar**:
  dependen de la plataforma o del pipeline de release propio; no se abordan.
- **OAuth de proveedores desde la UI**: el login vive en el `auth.json` global;
  no hay gestión de cuentas por contexto y no es el foco ahora.

## Orden sugerido si se lleva a tareas

1. Nota al rechazar permiso (arreglo pequeño, independiente).
2. Inbox/cola de mensajes (`delivery`, `inbox`, eventos) con UI mínima sobre el
   composer y tests de dominio/adaptador/UI.
3. Revert de conversación (`session.revert.*`) sin ficheros primero.
4. Lote de mejoras baratas de UI: resaltado intra-línea del diff, `file.find`
   para salto rápido de ficheros, ancho completo del chat y presets Linear.
5. Comandos shell en chat (validar salida en vivo contra servidor 2.6.x) e
   imágenes del inspector de contexto.

Todas las propuestas que dependen de API 2.6.x quedan sujetas a la misma
verificación manual pendiente que el resto de la fase 2 (la máquina de
desarrollo tiene `opencode` 2.4.5).
