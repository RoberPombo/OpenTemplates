---
contract: local-plans/v1
revision: 1
approved_revision: 1
active_checkout: null
writer_session: null
status: in_progress
created_at: "2026-11-28T13:06:53+01:00"
updated_at: "2026-11-28T13:25:00+01:00"
meta_identity: "/home/alukard/Documentos/OpenConfApp/.git"
meta_key: "openconfapp-bf6d4dde39633532"
source_type: intent
source_reference: "intent:sha256:f9d6f568d724bce1af4f07fc006bc4d7f49ac7effeb394a0485d25ccf233bbaa"
source_key: "archivar-desarchivar-sesiones-listado-696e26acd19fd0a5"
tool: "OpenCode"
model: "unknown"
---

# Archivar y desarchivar sesiones desde el listado

> Borrador. No aprobado. Esta plantilla no es un plan y no autoriza nada.
> Aprobar el plan no autoriza implementar ninguna fase.

## Objective

Añadir al listado de sesiones la acción de **archivar** por sesión y un **modo/filtro «Archivadas»** para verlas y **restaurarlas**, usando `session.update({ sessionID, archived })` y `session.list({ archived })` del SDK de opencode, con actualización inmediata de la lista y soporte de los eventos `session.archived` / `session.unarchived`. El listado normal sigue excluyendo las sesiones archivadas. En paralelo, actualizar `docs/handoff.md` y dejar `docs/estado-plan-paridad.md` con la lista real de lo que queda (quitar entregas ya mergeadas).

## Acceptance criteria

Observables, no pasos de implementación:

- En `WorkspaceSessions`, cada sesión no activa tiene una acción «Archivar»; con confirmación (`root.confirm`) y solo se llama `session.update({ sessionID, archived: true })` tras aceptar; cancelar no hace nada.
- No se puede archivar la sesión activa: la acción está deshabilitada para la sesión abierta y el hook no la ejecuta (ver «Decisiones»).
- Existe un modo «Archivadas» en el listado: pide `session.list({ archived: true })`, muestra solo archivadas, ofrece «Restaurar» (`session.update({ sessionID, archived: false })`) y restaurar la quita del modo archivadas; el listado normal pide `archived: false` y no muestra archivadas.
- Tras archivar/restaurar, la lista se actualiza de inmediato (sin esperar al evento SSE): se refresca/recarga y la sesión desaparece o aparece en el modo correspondiente.
- Los eventos `session.archived` y `session.unarchived` refrescan la lista (`eventTouchesSessionList` los reconoce; consumidores ya se suscriben).
- `useChatSessions` expone `archiveSession` / `unarchiveSession`, modo `archivedView` + `setArchivedView`, respeta la sesión activa y mantiene el listado normal sin archivadas; se reexporta por `useChat`.
- El puerto `ChatGateway.session.list` acepta `archived?: boolean`; `ChatGateway.session.update` acepta `archived?: boolean` (y `title` deja de ser obligatorio); el adaptador `OpencodeChatGateway` lo reenvía; `toRawSessionSummaries` conserva el estado `archived`; `SessionSummary` gana `archived`.
- Tests: `src/domain/__tests__/sessions.test.ts`, `src/tests/opencodePayloads.test.ts`, `src/presentation/hooks/__tests__/useChatSessions.test.tsx`, `src/presentation/components/__tests__/WorkspaceSessions.test.tsx`, fake `src/tests/fakes.ts`, en verde.
- `docs/handoff.md` documenta la entrega (sección nueva y nota en «Historial de sesiones»).
- `docs/estado-plan-paridad.md`: «Qué queda» sin las entregas ya mergeadas (**Fusionar la ganadora de una carrera**, **Issues de GitHub con `gh`**, **Selector de elemento en preview**) ni **Archivar sesiones** (implementada en esta rama), renumerada y con instantánea actualizada.

## Non-goals

- No se crea una sesión nueva automáticamente al archivar la activa ni se cierra/cambia la sesión por el usuario: se bloquea (ver «Decisiones»); el usuario cambia de sesión y archiva la otra.
- No se borra nada: archivar es reversible; `session.remove` no cambia.
- No se toca `StepSessions`, `FeatureView`, carreras, `useChatTransfer`, `useChatGoal`, `src-tauri` ni la CLI; sin cambios en CSP, capacidades Tauri, rutas ni dependencias nuevas.
- No se verifica en runtime contra un `opencode serve` real como parte de esta entrega (se anota como verificación manual sugerida); los tests usan fakes del SDK.
- No se commitea, no se crea rama, no se publica nada sin permiso explícito del usuario. No se toca `docs/estado-plan-paridad.md` más allá de la lista «Qué queda» + instantánea.
- No se reestructura `WorkspaceSessions` para reutilizar `useChatSessions` (mantiene su estado local actual); ambos listados reciben la misma capacidad.

## Repositories and paths

| Repository                                                         | Canonical checkout / worktree                                                                                                                                                              | Paths in scope                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| OpenTemplates (`opentemplates`, remoto `RoberPombo/OpenTemplates`) | `/home/alukard/Documentos/OpenConfApp`, rama `develop` (`origin` = `git@github.com:RoberPombo/OpenTemplates.git`); la entrega irá en una rama `feature/...` desde `develop`, sin commitear | `src/domain/chat/sessions.ts`, `src/domain/repositories/ChatGateway.ts`, `src/data/OpencodeChatGateway.ts`, `src/data/opencodePayloads.ts`, `src/presentation/hooks/useChatSessions.ts`, `src/presentation/hooks/useChat.ts`, `src/presentation/components/WorkspaceSessions.tsx`, `src/tests/fakes.ts`, `src/tests/opencodePayloads.test.ts`, `src/domain/__tests__/sessions.test.ts`, `src/presentation/hooks/__tests__/useChatSessions.test.tsx`, `src/presentation/components/__tests__/WorkspaceSessions.test.tsx`, `docs/handoff.md`, `docs/estado-plan-paridad.md`, `.agents/plans/archivar-desarchivar-sesiones-listado-696e26acd19fd0a5/plan.md` |

Fuente del punto 4 de `docs/estado-plan-paridad.md` («**Archivar sesiones** (S). El listado ya excluye archivadas; falta el gesto.») y sección «Historial de sesiones» de `docs/handoff.md`. Convenciones: `docs/handoff.md`, `docs/estado-plan-paridad.md`, `AGENTS.md` global `/home/alukard/.config/opencode/AGENTS.md` (no hay `AGENTS.md` en el repo); `scripts/check-layers.mjs` (dominio sin React/SDK/`data`/`presentation`; presentación sin SDK Tauri/OpenCode ni `data`); `vitest`, `oxlint`, `oxfmt`, TypeScript; `src/domain` puro, `src/data` adaptadores, `src/presentation` React; `root.confirm` para confirmaciones (no `window.confirm`).

Alcance confirmado por inspección. No inspeccionado en profundidad: `src-tauri`, `src/presentation/components/StepSessions.tsx`, `src/presentation/hooks/useChatTransfer.ts`, `src/presentation/hooks/useChatGoal.ts`, otros paneles. El panel «Sesiones» renderizado es `WorkspaceSessions` (montado en `App.tsx`); `useChatSessions` alimenta `useChat`. `WorkspaceSessions` mantiene su propio estado local y no usa `useChatSessions`.

## SDK verification (`@opencode/client` 2.3.2, `node_modules/@opencode/client`)

Verificado en el paquete instalado antes de usar nada:

- `dist/promise/generated/types.d.ts` → `SessionUpdateInput` (~línea 4320): `{ sessionID; title?; metadata?; permissions?; archived?: boolean }`, `SessionUpdateOutput = void`. Confirma `session.update({ sessionID, archived: true | false })`.
- `dist/promise/generated/types.d.ts` → `SessionListInput` (~línea 4247): `{ limit?; order?; search?; parentID?; archived?: boolean; directory?; project?; subpath?; cursor? }`. Confirma `session.list({ archived })`. El adaptador actual reenvía `input` tal cual a `sdk.session.list`.
- `dist/promise/generated/types.d.ts` → `SessionArchived` (`type: "session.archived"`, `data.sessionID`, ~línea 1681) y `SessionUnarchived` (`type: "session.unarchived"`, `data.sessionID`, ~línea 1700); ambos en `SessionEventDurable` / `V2Event`. Confirma los eventos `session.archived` y `session.unarchived`.
- `dist/promise/generated/types.d.ts` → `SessionInfo.time.archived?: number` (~línea 4811); no hay `archived` de nivel superior en `SessionInfo`. El estrechado de dominio leerá `time.archived`.
- El adaptador actual ya hace `session.update: (input) => sdk.session.update(input)` y `session.list: (input) => sdk.session.list(input)` (`src/data/OpencodeChatGateway.ts`); el puerto es más estrecho que el SDK y es lo único que hay que ampliar.
- Hoy `session.archived` ya está en `SESSION_LIST_EVENTS` (`src/domain/chat/sessions.ts`); `session.unarchived` no.

## Public contracts affected

Modificados (fase única), sin borrar nada existente:

- **Dominio `src/domain/chat/sessions.ts`**: `SessionSummary` + `archived: boolean`; `RawSessionSummary` + `archived?: boolean`, `time.archived?: number`; `toSessionSummaries` rellena `archived`; `eventTouchesSessionList` reconoce `session.unarchived` (y sigue reconociendo `session.archived`).
- **Puerto `src/domain/repositories/ChatGateway.ts`**: `session.list` + `archived?: boolean` (en `ChatGateway` y `ChatServer`); `session.update` input `{ sessionID; title?; archived? }` (`title` pasa a opcional; output `Promise<unknown>`).
- **Adaptador `src/data/OpencodeChatGateway.ts`**: `list`/`update` reenvían `archived` (sin cambios de forma); **`src/data/opencodePayloads.ts` `toRawSessionSummaries`**: conserva `archived` (de `session.archived` o `time.archived`).
- **Hook `useChatSessions`**: nuevo estado `archivedView` + `setArchivedView`; `refreshSessions` pide `session.list({ directory, limit: 100, archived: archivedView })`; nuevas `archiveSession(id): Promise<void>` / `unarchiveSession(id): Promise<void>`; `archiveSession` no actúa si `id === sessionId` (sesión activa); tras `session.update`, actualización inmediata del estado local + `refreshSessions`; errores → `sessionsError`. Reexportadas por `useChat`.
- **Componente `WorkspaceSessions.tsx`**: prop sin cambios; nuevo `archivedView` local; `refreshSessions` pide `archived: archivedView`; botón por fila «Archivar» (deshabilitado si es la sesión activa, confirmación `root.confirm`) / «Restaurar»; toggle «Ver archivadas» / «Ver activas»; actualización inmediata + `refreshSessions`; eventos `session.archived` / `session.unarchived` ya cubiertos por `eventTouchesSessionList`; copia en español; estado vacío «No hay sesiones archivadas.». `session.list` se llama con `archived`.
- **Tests**: se extienden los casos existentes citados; no se crean suites nuevas ni tests de reenvío puro del adaptador (convención del repo).
- **Docs**: `docs/handoff.md` (nota en «Historial de sesiones» + nueva sección «Estado tras archivar sesiones»), `docs/estado-plan-paridad.md` («Qué queda» + instantánea).
- **Fake de tests `src/tests/fakes.ts`**: `session.list` filtra por `archived`; `session.update` aplica `archived` (`time.archived`) y `title`; tipo de entrada `update` ampliado. Infraestructura de tests, no contrato de producto.

## Decisions

Ya decidido en el código o por convención:

- **Sesión activa (requisito del usuario, «decidirlo»):** se **bloquea** archivar la sesión activa. No se cierra ni se cambia de sesión automáticamente. Motivo: evitar dejar el chat apuntando a una sesión archivada / romper el streaming; operación reversible; el usuario puede cambiar de sesión y archivar la otra. Implementación: botón deshabilitado cuando `session.id === activeSessionId`; guard `if (id === sessionId) return` en `archiveSession`. (Alternativa descartada: cerrar/cambiar automáticamente antes de archivar, por añadir cambios de sesión no pedidos.) Se documenta en `docs/handoff.md`.
- **Confirmación («con confirmación si procede»):** sí para **archivar**, con diálogo `root.confirm` («¿Archivar la sesión «X»? Podrás restaurarla desde «Archivadas».»); no hay confirmación para **restaurar** (acción inversa, no destructiva); el borrado sigue con su confirmación actual. El hook no confirma; confirma la presentación.
- **Modo/filtro archivadas:** `archivedView` boolean; `session.list({ archived: <flag> })` server-side; normal `archived: false` (listado normal sigue excluyendo archivadas); archivadas `archived: true`; restaurar disponible en ese modo.
- **Actualización inmediata:** tras `await session.update(...)`, actualizar estado local al instante (quitar de la lista actual) y `await refreshSessions()`; además los eventos SSE `session.archived` / `session.unarchived` refrescan; sin depender de que llegue el evento.
- **Archivado representado** por `SessionSummary.archived` derivado de `time.archived` (`number`, epoch ms) / `archived`.
- **`session.update`** sin `title` opcional ahora; `archived` independiente; no se toca `renameSession`.
- **Sesión activa archivada por otra vía (evento externo `session.archived`):** fuera de alcance; solo se refresca la lista.
- **Rama:** `feature/archivar-sesiones` desde `develop`, sin commitear; commits en español con prefijo convencional si el usuario lo aprueba; puerta de cierre `pnpm check`, `pnpm build`, `cd src-tauri && cargo test`.
- **Plan storage:** `.agents/plans/archivar-desarchivar-sesiones-listado-696e26acd19fd0a5/plan.md` (contrato local-plans/v1; no hay ubicación canónica en repo). No se commitea.

### Open decision that needs the user

- Ninguna bloqueante. Por confirmar en revisión: etiquetas exactas de UI, si confirmación de archivar es deseada dado que es reversible, si «Archivadas» debe ocultar renombrar/duplicar/exportar/eliminar (hoy se mantienen, solo se cambia archivar↔restaurar), y si se debe implementar también la acción en `StepSessions`. (Ver «Non-goals».)

## Risks

- **Semántica de `archived` del servidor no verificada en runtime.** Los tipos del SDK lo confirman, pero no que `session.list({archived:false})` excluya `time.archived` en todos los backends. Mitigación: estado `archived` explícito + pedido `archived` al servidor; verificación manual con `opencode serve` real (env limpio, como `docs/estado-plan-paridad.md` «Cómo retomar»); tests con fake filtrante. Comprobar que no existe filtrado cliente previo que haya que ajustar.
- **Doble refresco con evento SSE.** `archiveSession` refresca y el evento `session.archived` refresca otra vez. Inofensivo (lista idempotente) pero ruidoso. Mitigación: aceptar; no deduplicar en esta fase.
- **`session.archived` evento + `archivedView`.** En modo archivadas, un evento `session.unarchived` re-pide la lista con `archived:true`. Correcto. En modo normal, `session.archived` re-pide con `archived:false`. Correcto.
- **`title` ahora opcional en `session.update`.** Cambio de contrato; solo se añade capacidad. Verificar que `renameSession` sigue pasando `title`.
- **Añadir `archived` a `SessionSummary`.** Cambio de forma; constructores en tests (`summary()` helper, fakes) se actualizan; `useChatGoal`/`useChatTransfer` solo leen `id`/`title`.
- **`WorkspaceSessions` no usa el hook.** Duplicación de lógica archive/unarchive entre hook y componente. Aceptada (no se refactoriza); semántica idéntica y testeada en ambos.
- **i18n/a11y.** Botones con `aria-label`, `title`, `disabled`; estado vacío; no se rompe `scripts/check-layers.mjs`.
- **`session.archived` evento ya en `SESSION_LIST_EVENTS`.** Añadir `session.unarchived`; no re-quitar `session.archived`. El payload `data.sessionID` no se usa (se re-pide lista).

## Phases

Propose **one** phase: a single vertical slice (dominio + puerto + adaptador + hook + componente + tests + docs) keeping build green; splitting by layer would leave invalid intermediate states and the user requires hook + component + domain + adapter together. Reviewed as a whole.

### Phase 1: Archivar / restaurar sesiones desde el listado (+ docs)

- state: awaiting_review
- depends_on: []
- authorization: 1
- acceptance:
  - `WorkspaceSessions`: acción «Archivar» por sesión no activa con confirmación; `session.update({ sessionID, archived: true })`; sesión activa no archivable; cancelar no llama al SDK.
  - Modo «Archivadas»: `session.list({ archived: true })`, «Restaurar» → `session.update({ sessionID, archived: false })`, listado normal `archived: false` sin archivadas, estado vacío propio.
  - Actualización inmediata de la lista tras archivar/restaurar; `eventTouchesSessionList` reconoce `session.archived` + `session.unarchived`; los consumidores refrescan.
  - `useChatSessions` expone `archiveSession`, `unarchiveSession`, `archivedView`, `setArchivedView`, pide `archived`, no archiva la sesión activa; reexportado por `useChat`.
  - `ChatGateway` (`session.list.archived`, `session.update.archived`, `title` opcional), `OpencodeChatGateway`, `toRawSessionSummaries`, `SessionSummary.archived`, `RawSessionSummary` actualizados; dominio sin SDK.
  - Tests (RED→GREEN) extendidos en los 4 ficheros + fake; `pnpm check` verde; `pnpm build` verde; `cargo test` en `src-tauri` verde; `pnpm check:layers` verde.
  - `docs/handoff.md` y `docs/estado-plan-paridad.md` actualizados (mergeadas fuera de «Qué queda»; «Archivar sesiones» fuera; renumerado; instantánea).
- tasks:
  - [ ] **Tests primero (RED):** dominio `sessions.test.ts`: `archived` en `toSessionSummaries`, `session.unarchived` en `eventTouchesSessionList`, actualizar `summary()`; `opencodePayloads.test.ts`: `toRawSessionSummaries` conserva `archived`; hook `useChatSessions.test.tsx`: `archiveSession` llama `session.update({sessionID, archived:true})` + inmediata + refresh, no actúa sobre sesión activa, `unarchiveSession`, `archivedView` pide `archived`, `setArchivedView`; componente `WorkspaceSessions.test.tsx`: actualizar llamada `session.list`, archivar con confirmación, cancelar, activa deshabilitada, restaurar, toggle archivadas, estado vacío, evento `session.unarchived`/`session.archived` recarga; fake `fakes.ts`.
  - [ ] **Dominio:** `SessionSummary.archived`, `RawSessionSummary`, `toSessionSummaries`, `eventTouchesSessionList` + `session.unarchived`.
  - [ ] **Puerto:** `ChatGateway.session.list.archived`, `session.update.archived`, `title` opcional (ChatGateway + ChatServer).
  - [ ] **Datos:** `OpencodeChatGateway` reenvía; `toRawSessionSummaries` `archived`.
  - [ ] **Hook:** `useChatSessions` `archivedView`/`setArchivedView`, `archiveSession`/`unarchiveSession`, `refreshSessions` `archived`, guard sesión activa, actualización inmediata; reexportar en `useChat`.
  - [ ] **Componente:** `WorkspaceSessions` toggle + archivar + restaurar + confirmación + activa deshabilitada + inmediata + copia español + estado vacío.
  - [ ] **Fake:** `src/tests/fakes.ts`.
  - [ ] **Docs:** `docs/handoff.md`, `docs/estado-plan-paridad.md`.
- checks:
  - **Focused RED/GREEN:** `pnpm vitest run src/domain/__tests__/sessions.test.ts src/tests/opencodePayloads.test.ts src/presentation/hooks/__tests__/useChatSessions.test.tsx src/presentation/components/__tests__/WorkspaceSessions.test.tsx` (nuevos casos vistos fallar antes de implementar; verdes tras). No se inventan nombres de test ni resultados.
  - **Mandatory closing gate:** `pnpm check` (`pnpm check:layers && pnpm typecheck && pnpm lint && pnpm format:check && pnpm test`); `pnpm build` (`tsc && vite build`); `cd src-tauri && cargo test`. (Se ejecutan al implementar, no durante la planificación.)
  - **Independent:** no exige gate independiente más allá del repo; revisión humana de la sección; verificación manual sugerida con `opencode serve` real (comando en `docs/estado-plan-paridad.md`) ya indicada en Riesgos.
- evidence: implementación en `feature/archivar-sesiones`. Focused `pnpm vitest run src/domain/__tests__/sessions.test.ts src/tests/opencodePayloads.test.ts src/presentation/hooks/__tests__/useChatSessions.test.tsx src/presentation/components/__tests__/WorkspaceSessions.test.tsx src/presentation/hooks/__tests__/useChatTransfer.test.tsx` → 5 files, 66 tests passed. `pnpm check` → check:layers + typecheck + oxlint + oxfmt + vitest: 89 files, 838 tests passed. `pnpm build` (`tsc && vite build`) → built. `cd src-tauri && cargo test` → 115 passed, 2 ignored (3 suites). `OpencodeChatGateway` sin cambios (reenvío puro `sdk.session.update/list(input)`; verificado). Format `oxfmt` aplicado. No commiteado ni publicado. Docs `docs/handoff.md` + `docs/estado-plan-paridad.md`.
- checkpoint: Fase 1 implementada (dominio, puerto, datos, hook, componente, tests, docs); puerta de cierre verde (`pnpm check`, `pnpm build`, `cargo test`). `awaiting_review`.
- next_action: Revisión humana de `awaiting_review`. Verificación manual sugerida con `opencode serve` real. Sin commitear/publicar sin permiso.

## Gates

- **Focused:** RED→GREEN en los tests seleccionados arriba (dominio, payloads, hook, componente) antes/después de implementar; no se ejecuta ahora.
- **Closing:** `pnpm check` + `pnpm build` + `cd src-tauri && cargo test` (memoria del proyecto y `docs/estado-plan-paridad.md`).
- **Independent:** revisión humana; `pnpm check:layers` incluido en `pnpm check`; sin gate extra del repo. Verificación manual contra `opencode serve` real recomendada (no bloqueante).

Planning itself does not run suites, linters, builds or coverage.

## History

- revision 1: created as a draft. No approval. No phase authorized. `tool: OpenCode`, `model: unknown` (no se expone de forma veraz).
- revision 1: explicit human approval of revision 1 received; phase 1 `in_progress`. Not accepted.
- revision 1: phase 1 implemented; `pnpm check` + `pnpm build` + `cargo test` green; `awaiting_review`. Not accepted; no commit/publish.

## Next permitted action

Phase 1 `awaiting_review`; closing gate green. Human review; acceptance not granted. No commit, no publication without explicit permission.
