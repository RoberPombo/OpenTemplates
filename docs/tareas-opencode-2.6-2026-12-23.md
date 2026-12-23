# Tareas propuestas a partir de opencode 2.6 (2026-12-23)

Revisión de novedades de opencode entre `@opencode/client` 2.5.1 (instalado) y
opencode v2.6.7 (última release estable, 2026-12-22). Tres tareas priorizadas,
de menor a mayor coste. Ninguna toca código todavía.

Descartado por alcance vigente: voz/speech/transcripción, automations, plugins
GUI (son de la UI de opencode), cliente nativo Rust y `experimental.secret.*`
(eliminado en 2.6.7; el repo no lo usa).

## T1 — Subir `@opencode/client` a 2.6.7

**Por qué**: alinear protocolo con el servidor 2.6.x, quitar deuda y habilitar
los tipos nuevos (`experimental.session.asset`, descubrimiento de proveedores,
etc.). El SDK añade ~13 kB sin minificar al dist; el presupuesto de bundle
(414,13 / 515 kB) lo absorbe.

**Alcance**:

- `package.json` y `pnpm-lock.yaml`: `@opencode/client` exacto `2.6.7`.
- No hay API usada que desaparezca (`experimental.secret` no se usa; el resto
  de cambios de tipos son aditivos).
- Revisar que los tipos generados no obliguen a tocar `opencodePayloads.ts`.

**Criterios de aceptación**:

- `pnpm test`, `pnpm typecheck`, `pnpm build` y `pnpm check:bundle` en verde.
- Verificar contra `opencode serve` real v2.6.x los flujos de chat, permisos,
  formularios, PTY y suscripción de eventos (comando de arranque en
  `estado-plan-paridad.md` §«Cómo retomar»).
- Anotar la subida en `docs/handoff.md` y `docs/historial-entregas.md`.

## T2 — Exportar sesión como Markdown

**Por qué**: novedad de 2.6.7 (`Export → Markdown`). OpenTemplates ya exporta e
importa JSON (`session.export/import`) y sanea en dominio; Markdown es solo una
representación de lectura, sin endpoint nuevo.

**Alcance**:

- `src/domain/chat/` (p. ej. `markdownExport.ts`): función pura
  `sessionToMarkdown(transfer)` que recorra `info.title` y `messages`, pinte
  rol usuario/agente, texto, razonamiento, llamadas a herramientas con su
  estado, y escape lo necesario para no romper el Markdown. Debe aceptar la
  transferencia ya saneada (`sanitizeTransfer`) y no incluir rutas ni
  credenciales cuando `sanitized` es true.
- `src/domain/chat/transfer.ts`: extensión sugerida `.md` (hoy
  `suggestedSessionFileName` propone `.json`); reutilizar el mismo saneado.
- `src/presentation/hooks/useChatTransfer.ts`: `exportSession(id, sanitize,
  format?: "json" | "markdown")` o función hermana; mantener el
  comportamiento actual (Alt+clic sin sanear, confirmación de sobrescritura).
- UI mínima, sin proliferar botones: en `WorkspaceSessions.tsx` el botón de
  exportar sigue en JSON; añadir acción «Exportar como Markdown» en el menú
  contextual o en la paleta (`domain/palette/catalog.ts`, junto a
  `session.export`).
- Tests: unitarios de dominio (texto, herramientas, escape, saneado) y del
  hook (nombre `.md`, cancelado no avisa, sobrescritura).

**Criterios de aceptación**:

- Exportar una sesión real produce un `.md` legible que un humano puede
  revisar y compartir; con saneado no aparece ninguna ruta ni credencial.
- `pnpm check` en verde.

## T3 — Panel de media/adjuntos con `session_asset` (spike + implementación)

**Por qué**: opencode 2.6 expone `session.asset` y eventos
`session.asset.added/updated/removed` (flag experimental `session_asset`,
apagado por defecto). La app hoy no muestra adjuntos ni media de la sesión.

**Alcance**:

1. **Spike con servidor real** (antes de UI): arrancar `opencode serve` 2.6.x
   con `experimental.session_asset: true`, generar una imagen adjunta, y
   confirmar forma de `SessionAssetListResponse` (cursor, `counts`), qué
   `type`/`mime` devuelve, cómo se descarga el contenido (`blobID`/`path`) y
   si el flag es por workspace o global. Dejar notas en el handoff.
2. **Config**: flag opt-in por workspace `experimental_session_asset` en
   `src-tauri/src/config.rs` (mismo patrón que `experimental_todo` /
   `experimental_full_codemode`, con tests de render), tipo en `Workspace` y
   checkbox en Ajustes (`SettingsDialog.tsx`).
3. **Puerto/gateway**: añadir al puerto de chat la operación de listar assets
   y descargar su contenido; adaptador en `OpencodeChatGateway.ts` y
   estrechado en `opencodePayloads.ts`. Manejar cursor y `counts`.
4. **UI**: sección «Media» en el inspector o pestaña del workspace con miniaturas
   agrupadas por tipo y estado vacío cuando el flag está apagado. Refresco por
   los eventos `session.asset.*` que ya llegan por `sdk.event.subscribe`; no
   sondear.
5. **Tests**: payloads inválidos → lista vacía; flag apagado → nada se pide;
   refresco por evento; apertura de un asset.

**Criterios de aceptación**:

- Con el flag activo, una imagen generada o adjunta en la sesión aparece en la
  UI y se puede abrir; con el flag apagado no se hace ninguna petición.
- `pnpm check`, `pnpm build` y `cargo test --locked` en verde.

## Opcional barato (no prioritario)

- **ETag/304 en catálogos**: el servidor 2.6.4 devuelve `ETag`/304 para
  `/api/config`, `/api/model`, `/api/provider`, `/api/agent`, `/api/skill`,
  `/api/project` y `/api/location`. El SDK admite `fetch` propio en
  `OpenCode.make`, así que se puede envolver el fetch con una caché en memoria
  (clave URL, `If-None-Match`, reconstruir `Response` 200 con el cuerpo
  cacheado al recibir 304) limitada a esos GET. Los catálogos se cargan sobre
  todo al cambiar de workspace o montar la vista, así que el ahorro esperado es
  modesto; medir antes de mantenerlo.
- **Full width / HTML inline en preview** (2.6.5/2.6.7): solo si el dock de
  preview lo permite sin tocar CSP.
