# Tareas opencode 2.6 — fase 2 (2026-12-24)

Segunda tanda a partir de las novedades de opencode 2.6 y del cliente
`@opencode/client` 2.6.7 ya integrado en `develop` (`0060956`). Cada tarea va en
su propia rama desde `develop` y se implementa con tests; la verificación
manual contra `opencode serve` 2.6.x queda pendiente mientras la máquina tenga
v2.4.5. Criterio común: `pnpm check`, `pnpm build`, `pnpm check:bundle` y, si se
toca Rust, `cargo test --locked`, `cargo clippy --all-targets --locked -- -D
warnings` y `cargo fmt --check` en verde.

## T1 — Inspector de contexto de sesión

Rama: `feature/contexto-inspector`.

**Por qué**: `experimental.session.contextUsage` devuelve el desglose real de la
ventana de contexto (medido/límite, trigger de compactación, buckets, caché,
media y compactaciones) y `contextRaw` el prompt real enviado al modelo. La app
solo pinta una ratio aproximada en el inspector.

**Alcance**:

- Dominio (`src/domain/chat/context.ts` o similar): tipos estructurales y
  normalización de `SessionContextUsageInfo` y `SessionContextUsageRawInfo`
  (ventana, buckets con sus items, caché, media, compactaciones y pasos).
- Puerto `ChatGateway`/`ChatServer`: operación para consultar el uso de contexto
  y, opcionalmente, el prompt crudo de una sesión.
- Adaptador `OpencodeChatGateway` + estrechado en `opencodePayloads.ts`; errores
  del endpoint (servidor antiguo sin el método o flag ausente) se degradan sin
  romper el inspector.
- UI en `Inspector.tsx` (Resumen o pestaña nueva «Contexto»): barra
  medido/límite con marca de compactación, aviso cuando se acerca al trigger,
  desglose por bucket legible, caché y compactaciones; vista desplegable del
  prompt crudo por slot/rol si el usuario la pide (sin volcar texto enorme de
  golpe).
- Tests de dominio, de payloads, del hook y de la UI; ampliar el fake de
  `src/tests/fakes.ts` con un payload por defecto válido.

## T2 — Visor de logs de sesión

Rama: `feature/logs-sesion`.

**Por qué**: `experimental.session.log` es un `AsyncIterable` con
`{ sessionID, after?, follow? }`. El handoff tiene «logs en la UI» como hueco
consciente; sirve para depurar sesiones y contexto sin salir de la app.

**Alcance**:

- Puerto/gateway para abrir el stream de logs de una sesión (con `follow` y
  cancelación por `AbortSignal`) y estrechar cada `SessionLogItem` a una línea
  legible (nivel/mensaje/tiempo) sin romper con elementos desconocidos.
- UI: pestaña o sección «Logs» en el inspector del workspace con botón de
  seguir/pausar y limpieza al cambiar de sesión; límite de líneas en memoria
  (ring buffer) para no crecer sin tope. Estado vacío y error legible.
- Manejo de `AbortController` al desmontar o cambiar de sesión; sin bucles de
  reconexión agresivos.
- Tests de dominio, del adaptador con un async iterable falso y de la UI.

## T3 — Caché condicional ETag/304 en catálogos

Rama: `feature/etag-catalogos`.

**Por qué**: el servidor 2.6.4 devuelve `ETag`/304 para `/api/config`,
`/api/model`, `/api/provider`, `/api/agent`, `/api/skill`, `/api/project` y
`/api/location`. `@opencode/client` permite pasar un `fetch` propio a
`OpenCode.make`.

**Alcance**:

- Envoltorio de `fetch` en `createChatGateway` (o módulo aparte en `data/`) con
  caché en memoria limitada por URL para GET a esos catálogos: envía
  `If-None-Match`, guarda cuerpo + ETag y, ante un 304, reconstruye una
  `Response` 200 con el cuerpo cacheado. No cachear errores, streams ni
  peticiones con auth distinta; invalidar por tamaño máximo de entradas.
- Respetar la auth básica existente y no interferir con `/api/event`.
- Tests unitarios del envoltorio con `fetch` falso (200 con ETag, 304, cambio de
  cuerpo, error, límite de entradas) y verificar que el gateway sigue igual.
- Medir el bundle con `pnpm check:bundle`.

## T4 — Panel de media con `session_asset`

Rama: `feature/media-session-assets`.

**Por qué**: `experimental.session.asset` y los eventos `session.asset.*`
(indexados con `experimental.session_asset`) permiten listar imágenes, vídeo,
audio y documentos por sesión. Hoy no hay visor de media/adjuntos.

**Alcance**:

- Spike con tipos del SDK y, si se puede, servidor real: forma de
  `SessionAssetListResponse` (cursor, `counts`), campos útiles de
  `SessionAssetInfo`, y cómo se obtiene el contenido (`blobID`/`path`/`text`).
  Anotar conclusiones en el handoff.
- Flag opt-in por workspace `experimental_session_asset` en
  `src-tauri/src/config.rs` (patrón de `experimental_todo`), tipo de workspace,
  comando de guardado y checkbox en Ajustes.
- Puerto/gateway para listar assets (cursor, filtros por tipo) y, si el spike
  identifica un endpoint claro, abrir su contenido; eventos `session.asset.*`
  para refrescar sin sondear.
- UI: sección «Media» en el inspector (o pestaña propia) con agrupación por
  tipo, miniaturas/iconos, estado vacío y ningún fetch si el flag está apagado.
- Tests de config Rust, payloads, hook y UI.

## T5 — Descubrimiento de modelos en proveedores propios

Rama: `feature/provider-discovery`.

**Por qué**: opencode 2.6 admite `providers.<id>.discovery`
(`openai`/`openrouter`/`litellm`) para listar modelos de un proveedor propio
sin escribirlos a mano.

**Alcance**:

- Explorar cómo entran hoy los proveedores propios en la config renderizada
  (`render_config` conserva `providers` de la global) y decidir la superficie
  mínima de producto: campo en perfil/ajustes o soporte de config.
- Implementar el descubrimiento si encaja sin abrir un editor de config
  completo; si no, dejar decisión documentada y no forzar UI.
- Tests de render/config y UI si la hay.

## T6 — Preview: ancho completo y HTML inline

Rama: `feature/preview-fullwidth`.

**Por qué**: opencode 2.6.5 añade «Full width» en previews y 2.6.7 previsualiza
HTML local inline.

**Alcance**:

- Inspeccionar `PreviewDock` y el `preview` del backend: añadir toggle de ancho
  completo persistente si encaja con el diseño actual.
- Valorar HTML inline solo si no relaja CSP ni rompe el aislamiento del
  iframe/proxy; si no es viable, documentar el motivo y no tocarlo.
- Tests de UI/preferencia y `seguridad.md` si cambia algo de CSP.
