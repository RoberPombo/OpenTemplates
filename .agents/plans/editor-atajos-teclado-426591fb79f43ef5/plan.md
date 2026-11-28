---
contract: local-plans/v1
revision: 1
approved_revision: 1
active_checkout: null
writer_session: null
status: in_progress
created_at: "2026-11-29T00:37:45+01:00"
updated_at: "2026-11-29T00:46:31+01:00"
meta_identity: "/home/alukard/Documentos/OpenConfApp/.git"
meta_key: "openconfapp-bf6d4dde39633532"
source_type: intent
source_reference: "intent:editor-atajos-teclado"
source_key: "editor-atajos-teclado-426591fb79f43ef5"
---

# Editor de atajos de teclado por usuario

> Revisión 1 aprobada por el usuario con autorización explícita de la fase 1.

## Objective

Permitir que cada usuario personalice desde Ajustes → Atajos las combinaciones de las acciones existentes: capturar una combinación, verla formateada, guardarla, resolver conflictos, recibir avisos de atajos reservados y restaurar un atajo o todos. Los atajos efectivos (por defecto + overrides) deben aplicarse al instante en `App.tsx`, la paleta y la propia página, y sobrevivir a reiniciar la app.

## Acceptance criteria

- Ajustes → Atajos lista cada acción del catálogo con su combinación efectiva formateada según la plataforma y botones para cambiarla y restaurarla.
- Al pulsar «Cambiar», la app captura la siguiente combinación, ignora las pulsaciones que solo son modificadores y muestra la etiqueta formateada y los avisos antes de guardar.
- Guardar una combinación válida actualiza al instante la página, la paleta y el teclado global de `App.tsx`, y queda persistida en `opentemplates:shortcuts`; al reiniciar, la página y el teclado la usan.
- Si la combinación choca con otra acción, se avisa con el nombre de esa acción y se ofrece «Sustituir» o «Cancelar»; cancelar no escribe nada. Sustituir deja a la otra acción sin atajo, con opción de restaurarla.
- Se rechazan las teclas sueltas que romperían la escritura (cualquier tecla sin Ctrl/Cmd ni Alt, salvo Escape), las combinaciones que solo usan Shift y las pulsaciones sin tecla final, con un mensaje visible y sin persistir nada.
- Los atajos reservados por el sistema o por la ventana (por ejemplo Cmd/Ctrl+W, Cmd/Ctrl+Q, Cmd/Ctrl+R, Cmd/Ctrl+C/V/X/A/Z, F5, F11, F12, Cmd/Ctrl+Shift+I y Alt+F4) muestran un aviso con su motivo y permiten guardar de forma explícita o cancelar.
- «Restaurar» vuelve al valor por defecto de esa acción y elimina su override; «Restaurar todos» deja el catálogo como los valores por defecto y borra la preferencia.
- La paleta de comandos muestra la combinación efectiva de cada acción y oculta la etiqueta cuando la acción se quedó sin atajo.
- `docs/handoff.md` y `docs/estado-plan-paridad.md` documentan la entrega y retiran el pendiente de personalización.
- `pnpm check`, `pnpm build` y `cargo test` en `src-tauri` pasan en verde.

## Non-goals

- No se añaden, borran ni renombran acciones del catálogo `KEYBINDINGS`; solo se editan sus combinaciones.
- No hay atajos por workspace ni por perfil: la preferencia es global para el usuario de la instalación.
- No se implementan secuencias de varias pulsaciones, gestos de ratón, importación/exportación de atajos ni sincronización entre equipos.
- No se cambia el significado de las acciones ni se tocan los handlers de la paleta.
- No hay cambios en Rust ni en el backend.
- Sustituir un conflicto no intercambia atajos: deja a la otra acción sin combinación.

## Repositories and paths

| Repository                                             | Canonical checkout / worktree                      | Paths in scope                                                                                                                                                                                                                                                                                                                                                                    |
| ------------------------------------------------------ | -------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| OpenTemplates (`/home/alukard/Documentos/OpenConfApp`) | Rama `feature/editor-atajos` en el checkout actual | `src/domain/palette/keybindings.ts`, `src/domain/palette/catalog.ts`, `src/domain/repositories/Preferences.ts`, `src/presentation/hooks/useShortcuts.ts` (nuevo), `src/presentation/components/ShortcutsSettings.tsx`, `src/presentation/components/SettingsDialog.tsx`, `src/App.tsx`, `src/styles.css`, tests de dominio y UI, `docs/handoff.md`, `docs/estado-plan-paridad.md` |

## Public contracts affected

- `src/domain/palette/keybindings.ts`: nuevos `ShortcutOverrides`, `effectiveKeybindings`, `effectiveShortcut`, `shortcutConflict`, `captureShortcut`, `validateShortcut`, `reservedShortcutReason`, `shortcutsEqual`, `parseShortcutOverrides` y `serializeShortcutOverrides`. `resolveShortcut`, `shortcutMatches` y `formatShortcut` conservan su firma actual; `formatShortcut` añade etiquetas para teclas especiales (espacio y similares).
- `src/domain/repositories/Preferences.ts`: nueva clave `prefKeys.shortcuts` con valor `opentemplates:shortcuts`.
- `src/domain/palette/catalog.ts`: `PaletteContext` acepta `shortcuts?: ShortcutOverrides`; `buildPaletteCommands` resuelve la combinación efectiva por acción.
- `src/presentation/hooks/useShortcuts.ts`: hook nuevo que lee, aplica, persiste y restaura overrides y expone `overrides`, `bindings`, `assign`, `reset` y `resetAll`.
- `src/presentation/components/ShortcutsSettings.tsx`: pasa a recibir `overrides`, `onAssign`, `onReset` y `onResetAll`; deja de ser una lista de solo lectura.
- `src/presentation/components/SettingsDialog.tsx`: recibe y reenvía los overrides y callbacks de atajos a `ShortcutsSettings`.
- `src/App.tsx`: usa los bindings efectivos en el listener global y en la etiqueta del botón «Comandos», y pasa los overrides al diálogo de ajustes.
- Textos nuevos visibles: «Cambiar», «Restaurar», «Restaurar todos», «Pulsa la combinación», «Asignar Esc», «Sin atajo», «Ya lo usa «…»», «Sustituir», el aviso de reservado y el error de tecla suelta.
- Suites de tests: `src/domain/__tests__/keybindings.test.ts` y `src/domain/__tests__/palette.test.ts` se amplían; `src/presentation/components/__tests__/ShortcutsSettings.test.tsx` se reescribe; `src/__tests__/App.test.tsx` se amplía.

## Decisions

- Persistencia en una sola clave con JSON `{ [id]: Shortcut | null }`, serializada en el orden de `KEYBINDINGS`. `null` significa «esta acción se quedó sin atajo» y es el resultado de sustituir un conflicto.
- Sustituir limpia el atajo de la acción en conflicto en vez de intercambiarlos, para no encadenar conflictos y que el resultado sea predecible.
- Los atajos reservados avisan pero se pueden guardar: el requisito pide avisar, no bloquear, y siempre queda «Restaurar».
- Las teclas sueltas se bloquean salvo Escape y las combinaciones con solo Shift también, porque escribirían texto normal o mayúsculas dentro del composer. Los modificadores solos se ignoran durante la captura.
- Escape cancela la captura para que el gesto sea predecible; para asignar Escape hay un botón explícito «Asignar Esc».
- `App.tsx` es el dueño del estado mediante `useShortcuts` y lo pasa a `SettingsDialog` por props, igual que el resto de ajustes. Así el listener global se actualiza al guardar sin un singleton ni recargar.
- El parser descarta ids desconocidos, formas inválidas y combinaciones prohibidas (teclas sueltas distintas de Escape), de modo que una preferencia corrupta o editada a mano degrada a los valores por defecto y no rompe la escritura.
- La preferencia es global para la instalación; no se indexa por workspace ni por perfil.
- Una sola fase: el editor, la persistencia, la aplicación efectiva en App/paleta/página, los tests y la documentación forman una única entrega vertical que se revisa junta.

## Risks

- Un atajo reservado puede no llegar nunca al webview: se avisa con su motivo, se permite cancelar y restaurar; los tests solo garantizan el aviso, no el comportamiento del sistema operativo.
- El listener global y la captura podrían pelearse: los ajustes ya viven en un `.modal-backdrop` que `App.tsx` ignora, y la captura hace `preventDefault`/`stopPropagation`; se comprobará en el test de UI.
- Una acción sin atajo (`null`) podría romper la paleta o la etiqueta del botón: `effectiveKeybindings` la excluye y la UI trata `undefined` como «Sin atajo»; hay tests para ambos casos.
- Cambiar los defaults rompería tests y usuarios existentes: el catálogo por defecto y las combinaciones actuales no se tocan.
- JSON inválido o antiguo en `localStorage`: `parseShortcutOverrides` degrada sin lanzar y el test cubre JSON roto, id desconocido y forma inválida.
- El estado del diálogo podría quedar desincronizado del listener si se guardara solo en preferencias: al ser `App.tsx` el dueño del estado, el guardado actualiza el mismo estado que usa el listener.

## Phases

### Phase 1: Editor, resolución efectiva y persistencia

- state: awaiting_review
- depends_on: []
- authorization: revision 1
- acceptance:
  - Ajustes → Atajos permite capturar, previsualizar, guardar, resolver conflictos, avisar de reservados y restaurar uno o todos.
  - Los atajos guardados se aplican al instante en la página, la paleta y el teclado global, y sobreviven a reiniciar.
  - Las combinaciones prohibidas no se guardan y los conflictos no se guardan sin elegir Sustituir.
  - Los tests de dominio y UI seleccionados pasan y la puerta de cierre queda en verde.
- tasks:
  - [x] Ampliar `keybindings.ts` con el modelo de overrides, resolución efectiva, conflicto, captura, validación, reservados y parseo/serialización.
  - [x] Añadir `prefKeys.shortcuts` y el hook `useShortcuts` con persistencia y restauración.
  - [x] Extender `PaletteContext` y `buildPaletteCommands` para usar la combinación efectiva.
  - [x] Conectar `App.tsx`: bindings efectivos en el listener, etiqueta de «Comandos» y props a `SettingsDialog`.
  - [x] Rehacer `ShortcutsSettings` con captura, avisos, conflicto, sustitución y restauración, y añadir los estilos necesarios en `styles.css`.
  - [x] Actualizar `docs/handoff.md` y `docs/estado-plan-paridad.md`.
  - [x] Ejecutar la puerta de cierre y registrar la evidencia.
- checks:
  - RED/GREEN: `pnpm vitest run src/domain/__tests__/keybindings.test.ts src/domain/__tests__/palette.test.ts src/presentation/components/__tests__/ShortcutsSettings.test.tsx src/__tests__/App.test.tsx`
  - Cierre: `pnpm check`, `pnpm build` y `cargo test` en `src-tauri`.
  - Revisión: lectura humana del diff y de los textos nuevos; no hay gate independiente adicional definido por el repo.
- evidence:
  - 2026-11-29, `pnpm vitest run src/domain/__tests__/keybindings.test.ts src/domain/__tests__/palette.test.ts src/presentation/components/__tests__/ShortcutsSettings.test.tsx src/__tests__/App.test.tsx`: 4 archivos y 69 tests en verde.
  - 2026-11-29, `pnpm check`: capas, `tsc`, `oxlint` y `oxfmt` sin errores; 93 archivos y 888 tests en verde.
  - 2026-11-29, `pnpm build`: 458 módulos transformados, build en 245 ms.
  - 2026-11-29, `cargo test` en `src-tauri`: 130 pasados, 2 ignorados.
  - Diff de código y docs: 13 archivos, +878/-50 (sin contar este plan).
  - 2026-11-29, commits `ffeba81` (plan) y `8c50153` (feature), rama publicada en `origin/feature/editor-atajos` y PR https://github.com/RoberPombo/OpenTemplates/pull/125 abierta contra `develop`.
- checkpoint: fase 1 implementada, commiteada y publicada en la PR #125 el 2026-11-29; pendiente de revisión humana.
- next_action: esperar la revisión de la PR #125. No fusionar ni publicar más cambios sin permiso explícito.

## Tests

Selección antes de implementar:

- `src/domain/__tests__/keybindings.test.ts` (ampliar, conservando los casos actuales):
  - overrides: sustituir una combinación, desasignar con `null`, ignorar ids desconocidos y mantener el orden del catálogo;
  - conflicto: detecta la otra acción, ignora la propia y devuelve `null` si no choca;
  - captura y validación: modificadores solos devuelven `null`, tecla suelta inválida, solo Shift inválido, Escape válido y reservado con motivo;
  - formato: se mantiene `Ctrl+K`, `⌘K`, flechas y `Esc`, y se cubre una tecla especial;
  - parseo: ida y vuelta, JSON roto, id desconocido, forma inválida y tecla suelta descartada.
- `src/domain/__tests__/palette.test.ts` (ampliar): la paleta usa el atajo efectivo y no muestra ninguno cuando el override es `null`.
- `src/presentation/components/__tests__/ShortcutsSettings.test.tsx` (reescribir con un arnés que use `useShortcuts` dentro de `AppProvider`):
  - captura una combinación nueva, ve la etiqueta formateada y comprueba la persistencia en `localStorage`;
  - conflicto: aviso con el nombre de la otra acción, «Sustituir» deja a la otra sin atajo y persiste ambos cambios, «Cancelar» no escribe;
  - restaurar un atajo y restaurar todos;
  - tecla suelta rechazada y atajo reservado avisado.
- `src/__tests__/App.test.tsx` (ampliar): con un override guardado, la combinación nueva abre la paleta y la antigua ya no.

No se prescribe un test nuevo por tarea ni se inventan resultados.

## Gates

- Focused: `pnpm vitest run src/domain/__tests__/keybindings.test.ts src/domain/__tests__/palette.test.ts src/presentation/components/__tests__/ShortcutsSettings.test.tsx src/__tests__/App.test.tsx` en RED antes de implementar y GREEN al terminar.
- Closing: `pnpm check`, `pnpm build` y `cargo test` en `src-tauri`, todos en verde.
- Independent: revisión humana del diff y de los textos; el repositorio no define otro gate.

Planificar no ejecuta suites, linters, builds ni cobertura.

## History

- revision 1: creado como borrador pendiente de aprobación. Aprobado por el usuario el 2026-11-29 con autorización explícita de la fase 1.
- revision 1 (fase 1): implementada y entregada para revisión el 2026-11-29, con la puerta de cierre en verde.
- revision 1 (entrega): commits `ffeba81` y `8c50153`, rama publicada y PR #125 abierta contra `develop`.

## Next permitted action

Esperar la revisión de la PR #125. No fusionar ni publicar más cambios sin permiso explícito.
