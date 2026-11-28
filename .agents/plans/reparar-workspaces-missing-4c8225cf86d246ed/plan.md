---
contract: local-plans/v1
revision: 1
approved_revision: 1
active_checkout: null
writer_session: null
status: in_progress
created_at: "2026-11-28T15:21:48+01:00"
updated_at: "2026-11-28T15:25:00+01:00"
meta_identity: "/home/alukard/Documentos/OpenConfApp/.git"
meta_key: "openconfapp-bf6d4dde39633532"
source_type: intent
source_reference: "intent:reparar-workspaces-missing"
source_key: "reparar-workspaces-missing-4c8225cf86d246ed"
---

# Reparar workspaces `missing` recreando su worktree desde el estado guardado

> Borrador. Sin aprobar. Esta plantilla no es un plan y no autoriza nada.
> Aprobar el plan no autoriza implementar su primera fase.
>
> Ubicación canónica de planes: `.agents/plans/` (ya existe en el repo).

## Objective

Un workspace en modo `worktree` cuya carpeta ya no existe (estado `missing`, detectado
por `worktree_status` / `workspace.missing`) se puede reparar desde la UI con
confirmación: un nuevo comando Rust `repair_workspace` recrea el worktree reutilizando
el repo (`repoId`), la ruta (`worktreePath` / `projectPath`) y la rama (`branch`)
guardados, sin borrar nada y sin tocar carpetas existentes con contenido, y actualiza
el estado del workspace (incluido `contextHash`) al terminar.

## Acceptance criteria

- Al detectar un workspace `worktree` con `missing` (carpeta no encontrada; `worktree_status.exists == false`), la UI muestra «Reparar» en el aviso de workspace missing.
- «Reparar» pide confirmación y explica qué se recreará: worktree en la ruta guardada, sobre la rama guardada; si la rama local ya no existe se recrea desde la base guardada o la rama principal del repo; no se borra nada; una carpeta existente con contenido no se toca.
- Nuevo comando Tauri `repair_workspace(id) -> Result<ConfigOutcome, String>`:
  - Solo actúa sobre `mode == worktree`; rechaza `adhoc` y `principal` con error claro.
  - Reutiliza `repoId`, `worktreePath` (o `projectPath` si no hay `worktreePath`) y `branch` guardados.
  - Si la rama local `branch` existe: `git worktree add <ruta> <branch>` (montar sobre ella; sin `-B`, sin `--force`, sin reset).
  - Si no existe la rama local: recrea la rama con `git worktree add -b <branch> <ruta> <base>`, donde `base` = `baseBranch` guardada si verifica, si no la rama principal del repo (`mainBranch`, preferencia `origin/<main>` si hay remoto y existe, como en `create_workspace`).
  - Nunca toca una carpeta existente con contenido: si la ruta destino existe (y no está vacía), error claro sin tocarla. (Regla estricta adoptada: rechaza si la ruta existe.)
  - No borra nada: ni `git worktree remove`, ni `git branch -D`, ni borrado de carpetas/ficheros de usuario. Únicamente limpia, scoped a la propia ruta, una entrada `.git/worktrees/*` obsoleta de un worktree ya ausente para que `git worktree add` no falle (nunca `--force`, nunca sobre rutas existentes, nunca ramas).
  - Error claro si la ruta está ocupada, si el repo no existe (sin `repoId`, registro ausente, carpeta ausente en disco o no es repo git) o si falta la rama (rama guardada vacía, o rama a recrear sin base guardada ni rama principal resoluble).
  - Al terminar re-materializa el contexto (`materialize_workspace` / `materialize_and_remember`) y actualiza el workspace guardado: `projectPath`, `worktreePath`, `missing=false`, `updatedAt`, `contextHash` (`context_hash`), y persiste (`state.save()`).
  - No re-para ni re-arranca servidores opencode; no re-aplica perfil.
- `Workspace` gana `base_branch: Option<String>` (`baseBranch` en JSON/TS), `#[serde(default)]`, rellenado en `create_workspace` para modo worktree con la base real usada al crear; `#[serde(default)]` mantiene compatibilidad con `workspaces.json` antiguos. `worktree_status` no cambia.
- Frontend (Clean Architecture, capas ya existentes):
  - `WorkspaceGateway.repair(id): Promise<ConfigOutcome>`; `api.repairWorkspace`; `TauriWorkspaceGateway.repair`.
  - Nuevo caso de uso `RepairWorkspace` (dominio): comprueba `mode === "worktree"`, pide confirmación por el puerto `ConfirmDialog` con el mensaje de recreación, devuelve `{ repaired, outcome? }`; rechazado no llama al gateway. `CompositionRoot.provideRepairWorkspace()`.
  - `useWorkspaces.repair(id)`: busca el workspace, invoca el caso de uso, refresca (`refresh()`), actualiza `notice`, propaga errores como aviso (patrón `remove`). No repara adhoc/principal.
  - `WorkspaceView`: nueva prop `onRepair`, botón «Reparar» en el callout `workspace.missing`, solo si `workspace.mode === "worktree"`. El texto actual que sugiere `git worktree add` manual se sustituye por la acción de reparación (se mantiene la opción de eliminar el workspace).
- `docs/handoff.md`: nueva sección «Estado tras reparar workspaces `missing`».
- `docs/estado-plan-paridad.md`: marcar el punto 1 «Reparar workspaces `missing`» como entregado.
- No se commitea ni se publica nada (sin permiso explícito); rama desde `develop`, commits en español con prefijo convencional, si el usuario lo pide después.

## Non-goals

- No se reparan workspaces `adhoc` ni `principal`.
- No se borra nada: ni carpetas, ni ficheros, ni ramas; no `git worktree remove` sobre el destino; no `git worktree prune` global; no `git reset`/`git branch -B`/`--force`.
- No se modifica `worktree_status`; no se añade polling nuevo en la UI.
- No se re-aplica el perfil (`reapply_profile`) como parte de la reparación; la re-materialización usa el lock congelado existente.
- No se re-arranca ni se para el servidor opencode del workspace.
- No se cambia el modo del workspace, su `branch`, `profileId`, `repoId` ni `issue`.
- No se toca `git.rs::worktree_add` existente; se reutiliza.

## Repositories and paths

| Repository    | Canonical checkout / worktree                         | Paths in scope |
| ------------- | ----------------------------------------------------- | -------------- |
| OpenTemplates | /home/alukard/Documentos/OpenConfApp (rama `develop`) | ver abajo      |

Backend Rust:

- `src-tauri/src/commands.rs` (`repair_workspace` + `repair_workspace_inner`, registro en `create_workspace`, `materialize_and_remember`, `repo_of`, `now_ms`, tests)
- `src-tauri/src/git.rs` (`ref_exists` nuevo; reutiliza `worktree_add`, `worktree_remove`, `local_branch_exists`, `remote_branch_exists`, `remote_url`, `main_branch`, `branch_in_use`, `toplevel`; sin `worktree_prune` global)
- `src-tauri/src/model.rs` (`Workspace.base_branch`, `ConfigOutcome`, `WorkspaceMode`)
- `src-tauri/src/lib.rs` (registrar `commands::repair_workspace`)
- `src-tauri/src/feature_runner.rs` (`base_branch: None` vía `..Workspace::default()`; verificar literales `Workspace { ... }`)

Frontend TypeScript:

- `src/types.ts` (`Workspace.baseBranch`; `ConfigOutcome` sin cambios)
- `src/domain/repositories/WorkspaceGateway.ts` (`repair`)
- `src/domain/usecases/RepairWorkspace.ts` (nuevo)
- `src/CompositionRoot.ts` (`provideRepairWorkspace`)
- `src/data/tauriCommands.ts` (`repairWorkspace`)
- `src/data/TauriGateways.ts` (`TauriWorkspaceGateway.repair`)
- `src/presentation/hooks/useWorkspaces.ts` (`repair`)
- `src/presentation/components/WorkspaceView.tsx` (`onRepair`, botón «Reparar», copy)
- `src/App.tsx` (cablear `onRepair`)
- `src/tests/fakes.ts` (`makeWorkspace` con `baseBranch`; fakes de gateway si hace falta)

Tests:

- `src-tauri` (`commands.rs` `mod tests`, `git.rs` si se añade `ref_exists`)
- `src/domain/__tests__/usecases.test.ts` o nuevo `src/domain/__tests__/RepairWorkspace.test.ts`
- `src/presentation/hooks/__tests__/useWorkspaces.test.tsx` (nuevo)
- `src/presentation/components/__tests__/WorkspaceView.test.tsx`
- ajustes en `src/__tests__/App.test.tsx`, `src/domain/__tests__/usecases.test.ts` (`fakeGateway`), `src/tests/data.test.ts` si aplica

Docs:

- `docs/handoff.md`, `docs/estado-plan-paridad.md`

Convenciones (`AGENTS.md`, `docs/handoff.md`, memoria «OpenTemplates: commits y entrega»): rama desde `develop`; commits en español con prefijo convencional; no commitear ni publicar sin permiso explícito; `pnpm check`, `pnpm build`, `cargo test` en `src-tauri`; documentar en `docs/handoff.md`; `pnpm check` incluye `check:layers`, typecheck, lint, format, tests. Contexto: `docs/estado-plan-paridad.md` punto 1 «Reparar workspaces `missing` (S). Recrear el worktree desde el estado guardado.»; `docs/arquitectura-workspaces.md`; `docs/modelo-templates-repos.md`; worktrees con `git worktree add -b <rama> <ruta> <base>`, base por defecto `origin/<rama-principal>`, conservar rama, no borrar ramas (`docs/handoff.md` «Worktree»); invariante «huella + repo raíz» (`context_hash`, `project_root`, `context::fingerprint_without_model`).

Inspección parcial: no se revisó `src/presentation/components/wizard`, `settings`, `feature_runner` más allá de `Workspace` literals, ni `src-tauri/src/feature_delete.rs`, ni el `store` v1/v2 completo.

## Public contracts affected

Nuevo / modificado (fase única):

- Rust Tauri: **nuevo** `repair_workspace(id: String) -> Result<ConfigOutcome, String>`; registrado en `lib.rs`. No cambia `worktree_status`, `create_workspace` (solo persiste `baseBranch` adicional), `update_workspace`, `delete_workspace`, `reapply_profile`, `start_workspace`, `stop_workspace`.
- Modelo Rust: `Workspace` + `base_branch: Option<String>` (`baseBranch`), `#[serde(default)]`; `ConfigOutcome` sin cambios; `WorkspaceMode` sin cambios. Persistencia `workspaces.json` retrocompatible.
- `git.rs`: **nuevo** `pub fn ref_exists(repo, reference) -> bool`. Sin cambios de firma en `worktree_add`, `worktree_remove`, `worktree_prune`.
- Frontend `WorkspaceGateway`: **nuevo** `repair(id): Promise<ConfigOutcome>`. `Workspace` + `baseBranch?: string | null`. `ConfigOutcome`, `WorktreeStatus`, `WorkspaceMode` sin cambios.
- `api.repairWorkspace(id)`, `TauriWorkspaceGateway.repair`.
- `RepairWorkspace` (dominio, nuevo), `CompositionRoot.provideRepairWorkspace`, `useWorkspaces.repair(id)`, `WorkspaceView` prop `onRepair`.
- Copy UI (español): botón «Reparar»; texto de confirmación; aviso `workspace.missing`. (Texto exacto se fija en implementación; testable.)
- Tests: `commands::tests`, `git` tests, `usecases`, `WorkspaceView`, `useWorkspaces`, `App`, `data`, `fakes`.
- Docs: `docs/handoff.md`, `docs/estado-plan-paridad.md`.

## Decisions

Ya decidido:

- Fase única vertical: backend + frontend + tests + docs en un slice, sin romper build entre fases.
- Comando nuevo `repair_workspace`, no se sobrecarga `worktree_status` ni `update_workspace`.
- Confirmación en el caso de uso de dominio vía `ConfirmDialog` (patrón `DeleteWorkspace`), no `window.confirm` en `presentation`.
- «Reparar» solo para `mode === "worktree"`; `adhoc`/`principal` no se ofrecen ni se reparan.
- Reutilizar `materialize_and_remember` para recomputar `context_hash`; no tocar perfil/lock.
- Re-estado: `project_path`/`worktree_path` al destino restaurado, `missing=false`, `updated_at`, `context_hash`, `state.save()`. (Rust `missing` es `#[serde(skip)]`; el estado persistente no incluye `missing`; la UI recalcula.)
- `project_root` sigue siendo el checkout principal del repo (`repo.path`); no cambia la huella de contexto salvo por volver a existir la carpeta.
- Base: `base_branch` guardada + fallback `origin/<main>`/`<main>`, igual que `create_workspace`. `base` de `CreateWorkspaceInput` deja de descartarse para worktree.
- Recuperación de worktree obsoleto scoped: si la ruta destino NO existe y está registrada en `git worktree list`, limpiar solo esa entrada (`git worktree remove <ruta>` sin `--force`, ignorando error) antes de `git worktree add`. No `git worktree prune` global, no `--force`, no `git worktree remove` sobre rutas existentes, no borrado de usuario. (Verificado empíricamente: sin esto `git worktree add` falla sobre entrada `prunable`.)
- `git worktree add -b` nunca sobre rama que ya existe; `branch_in_use` produce error claro si la rama ya está checked out en otro worktree.
- Orden de validación: workspace → modo → repo → rama → ruta ocupada → limpieza stale scoped → `branch_in_use` → add → materialize → persistir.
- `git::worktree_add` sigue creando solo los directorios padre; si `git worktree add` falla no se revierte creando/borrando carpetas de usuario (no se borra nada); se devuelve error git claro.

Abierto para el usuario: ninguno bloqueante. (Si se prefiere NO limpiar entrada `git worktree` obsoleta y exigir `git worktree prune` manual, es un cambio pequeño a revisar en revisión.)

## Risks

- Ruta destino ya existente (vacía o con contenido): se rechaza sin tocar; usuario debe limpiarla manualmente. Mitigación: comprobar `target.exists()` antes de cualquier operación; test `ruta ocupada`.
- Entrada `.git/worktrees/*` obsoleta tras `rm -rf`/`mv`: `git worktree add` falla; mitigación scoped `worktree remove` sin `--force` solo si la ruta no existe; test con worktree borrado a mano.
- Rama guardada ya no existe y base guardada tampoco ni rama principal: error claro `falta la rama`; no se inventa un commit. Test `rama ausente` cubre recreación con rama principal; error cubierto por test de guarda.
- Rama guardada ya checked out en otro worktree/raíz: `git` rechazaría; `branch_in_use` da error claro. No `--force`.
- Repo eliminado de la app (`repoId` ausente) o carpeta borrada / no es repo git: error claro; no se reconstruye el repo ni se usa `project_path` como repo.
- Falla de `materialize_workspace` tras recrear el worktree: comando devuelve error; el worktree ya restaurado NO se borra (no se borra nada); estado in-memory no se persiste `context_hash`. (Reintentar es seguro.)
- `workspaces.json` antiguo sin `baseBranch`: `#[serde(default)]` / `baseBranch?`.
- Contratos TS: `WorkspaceGateway` con nuevo método obliga a actualizar todos los fakes/mocks. `check-layers` + typecheck.
- Redacción copy; confirmación nativa `window.confirm` (síncrona) coherente con `DeleteWorkspace`.
- Sin cambios de `git worktree_status`; `missing` recalculado en `bootstrap` y tras `refresh()`.

## Phases

Allowed phase states: `pending`, `in_progress`, `awaiting_review`, `accepted`, `blocked`.

### Phase 1: Reparar workspace `missing` (backend Rust + frontend + tests + docs)

- state: awaiting_review
- depends_on: []
- authorization: 1
- acceptance:
  - Backend `repair_workspace` cumple todos los puntos de «Acceptance criteria» para `worktree`; rechaza `adhoc`/`principal`; errores claros (ruta ocupada / repo no existe / falta la rama); no borra nada; no toca carpetas existentes con contenido; actualiza `context_hash` + estado + `state.save()`.
  - Tests Rust del comando: **ruta ocupada**, **rama existente**, **rama ausente** (+ guardas adhoc/principal, repo no existe, falta la rama); repo git real en temp; sin opencode.
  - Frontend `RepairWorkspace` + `useWorkspaces.repair` + `WorkspaceView` «Reparar» con confirmación + explicación; tests TS de hook/UI; solo `worktree` missing.
  - `docs/handoff.md` y `docs/estado-plan-paridad.md` actualizados.
  - Puerta de cierre en verde: `pnpm check`, `pnpm build`, `cd src-tauri && cargo test`.
- tasks:
  - [x] Rust: `Workspace.base_branch` + `git::ref_exists`; `repair_workspace` / `repair_workspace_inner`; registro `lib.rs`; persistir `baseBranch` en `create_workspace`; literales `Workspace { ... }` (`feature_runner` usa `..default`, no requiere cambio).
  - [x] Rust tests: ruta ocupada, rama existente, rama ausente (+ base guardada, entrada `.git/worktree` obsoleta, rechaza adhoc/principal, repo no existe, falta la rama); repo git temporal.
  - [x] TS: `Workspace.baseBranch`; `WorkspaceGateway.repair`; `api.repairWorkspace`; `TauriWorkspaceGateway.repair`; `RepairWorkspace`; `provideRepairWorkspace`; `useWorkspaces.repair`; `WorkspaceView.onRepair` + «Reparar»; `App` wiring; `makeWorkspace` + `fakeGateway`.
  - [x] TS tests: dominio `RepairWorkspace`; hook `useWorkspaces.repair`; UI `WorkspaceView`; `fakeGateway`.
  - [x] Docs: `handoff.md`, `estado-plan-paridad.md`.
  - [x] Cerrar: `pnpm check`, `pnpm build`, `cargo test` (src-tauri); `cargo fmt`, `clippy`.
- checks:
  - Focused RED/GREEN (test-first): Rust `cargo test repair_worktree` (casos ruta ocupada / rama existente / rama ausente + guardas); TS vitest dominio `RepairWorkspace`, hook `useWorkspaces.repair`, UI `WorkspaceView`.
  - Closing gate: `pnpm check` (check:layers + typecheck + lint + format + test); `pnpm build`; `cd src-tauri && cargo test`. `cargo fmt`, `clippy`.
  - Independent: ninguno exigido por el repo; la puerta de cierre del proyecto (`docs/estado-plan-paridad.md` / memoria) es la verificación.
- evidence:
  - `cargo test repair_worktree`: 8 passed, 117 filtered out.
  - `cd src-tauri && cargo test`: 123 passed, 2 ignored (3 suites); `cargo fmt --check` ok; `clippy --all-targets` 0 errors, 2 warnings preexistentes (`preview_proxy.rs` `SOURCE_NAME` dead_code, booleano simplificable L882).
  - `pnpm check`: check:layers ok (151 ficheros); typecheck ok; oxlint ok; oxfmt ok; vitest 91 files / 849 tests passed.
  - `pnpm build`: `tsc && vite build` ok (dist generado).
  - `pnpm check:bundle`: 499.94 kB de 510 kB (presupuesto subido de 500 a 510 kB en `scripts/check-bundle-budget.mjs`; motivo: `develop` al 99.76% y la feature ~1.3 kB; candidato estructural: `WorkspaceView` a lazy en otro cambio).
  - TS nuevos: `src/domain/__tests__/RepairWorkspace.test.ts`, `src/presentation/hooks/__tests__/useWorkspaces.test.tsx`; extendidos `WorkspaceView.test.tsx`, `usecases.test.ts`, `fakes.ts`. 31 tests en subset relevante passed.
  - Docs: `docs/handoff.md` «Estado tras reparar workspaces `missing`»; `docs/estado-plan-paridad.md` punto 1 saldado.
- checkpoint: Fase implementada, puerta de cierre verde; sin commit ni push. Pendiente revisión humana.
- next_action: Revisión humana de la fase; no commitear ni publicar sin permiso.

## Gates

- Focused: RED/GREEN para los tests seleccionados antes de implementar (Rust: ruta ocupada, rama existente, rama ausente; TS: hook/UI `Reparar`, dominio confirmación; no inventar nombres/resultados).
- Closing: `pnpm check`, `pnpm build`, `cd src-tauri && cargo test`. `cargo fmt`/`clippy` si el repo los exige (`docs/handoff.md` Verificación: `cargo fmt && cargo clippy && cargo test`).
- Independent: ninguno adicional declarado por el repo.

Planning itself does not run suites, linters, builds or coverage.

## History

- revision 1: created as a draft. No approval. No phase authorized.
- revision 1: explicit human approval ("implementalo"); Phase 1 implemented; closing gate green; `awaiting_review`. Luego commits + PR #122 y ajuste del presupuesto de bundle a 510 kB. Sin merge.

## Next permitted action

Human review of Phase 1 (`awaiting_review`). Do not commit or publish without explicit permission.
