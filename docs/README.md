# Documentación de OpenTemplates

Índice de `docs/`. Para instalar, arrancar y entender el producto, empieza por el
[`README.md`](../README.md) de la raíz.

## Estado y seguimiento

| Documento | Para qué |
|---|---|
| [`handoff.md`](handoff.md) | Estado **vigente** por áreas: contextos y perfiles, workspaces, features, chat, inspector, preview, ajustes y plataforma |
| [`estado-plan-paridad.md`](estado-plan-paridad.md) | Cierre del plan de paridad: 15/15 features entregadas, verificación manual cerrada y lo que queda de verdad (release, dependencias y contextos) |
| [`historial-entregas.md`](historial-entregas.md) | Cronología de entregas y PRs; solo crece, no se reescribe |
| [`verificacion-manual-paridad.md`](verificacion-manual-paridad.md) | Checklist reproducible y resultados **PASS** de lo que necesita app, Wayland, `opencode` y GitHub reales |

## Verificación, seguridad y calidad

| Documento | Para qué |
|---|---|
| [`pruebas-manuales-ui.md`](pruebas-manuales-ui.md) | Controlar la app Tauri real con WebDriver y usar el sandbox de frontend como fallback |
| [`seguridad.md`](seguridad.md) | Modelo de confianza, CSP del preview, proxy del selector y pendientes que dependen de una persona |
| [`auditoria-seguridad-2026-11-29.md`](auditoria-seguridad-2026-11-29.md) | Auditoría de dependencias y seguridad de 2026-11-29 (Tauri 2.13, `cargo audit`, `pnpm audit`) |
| [`auditoria-clean-architecture-y-tests-2026-11-26.md`](auditoria-clean-architecture-y-tests-2026-11-26.md) | Auditoría de arquitectura, tests, seguridad y rendimiento del frontend |
| [`revision-clean-architecture-y-testing.md`](revision-clean-architecture-y-testing.md) | Revisión anterior de Clean Architecture y testing (2026-11-21) |
| [`medicion-rendimiento-2026-11-21.md`](medicion-rendimiento-2026-11-21.md) | Medición inicial de rendimiento con una traza real |

## Diseño y arquitectura

| Documento | Para qué |
|---|---|
| [`arquitectura-workspaces.md`](arquitectura-workspaces.md) | Contextos, workspaces, sesiones y aislamiento |
| [`modelo-templates-repos.md`](modelo-templates-repos.md) | Perfiles, proyectos y workspaces; huella y migración desde templates |
| [`modelo-features.md`](modelo-features.md) | Features, pasos y sesiones; naming y organización multirrepo |
| [`preview-viabilidad.md`](preview-viabilidad.md) | Decisión de viabilidad del preview y del selector de elemento (opción D) |
| [`eleccion-stack.md`](eleccion-stack.md) | Elección de stack de UI con medición de memoria |
| [`rendimiento-ui-y-decisiones.md`](rendimiento-ui-y-decisiones.md) | Enfoque de rendimiento de la UI y decisiones pendientes |
| [`chat-historial-incremental-2026-11-26.md`](chat-historial-incremental-2026-11-26.md) | Historial de chat incremental y límites de la API de opencode |
| [`decision-motor-pi-2026-12-02.md`](decision-motor-pi-2026-12-02.md) | Decisión de mantener opencode como motor: por qué Pi no compensa ahora y cuándo revisarlo (análisis en `archivo/`) |
| [`analisis-code-mode-2026-12-06.md`](analisis-code-mode-2026-12-06.md) | Code Mode de Claude Code y el `execute` nativo de opencode: qué hay ya, qué falta en la UI y qué no conviene reimplementar |
| [`tareas-opencode-2.6-2026-12-23.md`](tareas-opencode-2.6-2026-12-23.md) | Tareas priorizadas a partir de opencode 2.6: subir el cliente, exportar en Markdown y panel de media con `session_asset` |
| [`tareas-opencode-2.6-fase2-2026-12-24.md`](tareas-opencode-2.6-fase2-2026-12-24.md) | Segunda tanda de opencode 2.6: inspector de contexto, logs, ETag/304, media, descubrimiento de proveedores y preview |

## Producto y operación

| Documento | Para qué |
|---|---|
| [`analisis-openchamber-opencode-desktop.md`](analisis-openchamber-opencode-desktop.md) | Análisis de OpenChamber/OpenCode Desktop y origen del plan de paridad |
| [`revision-openchamber-2.11-2026-12-24.md`](revision-openchamber-2.11-2026-12-24.md) | Novedades de OpenChamber posteriores a 2.9.0 que encajan (y las descartadas) para OpenTemplates |
| [`releases.md`](releases.md) | Pipeline de release, updater, secretos y cómo probar una release |

## Convenciones

- **Documentos vivos** (`handoff.md`, `estado-plan-paridad.md`, este índice,
  `releases.md`, `seguridad.md`): se actualizan con el trabajo y describen el
  presente.
- **Historial** (`historial-entregas.md`): solo se añade al final; cada sección es
  la instantánea de su entrega.
- **Informes fechados** (`auditoria-…`, `medicion-…`, `revision-…`,
  `chat-historial-…`): no se reescriben; si cambia el estado, se añade un informe
  nuevo y se enlaza desde el handoff o el estado. Solo se corrigen enlaces o una
  afirmación de estado que haya quedado falsa.
- **Archivo** (`archivo/`): informes conservados que ya no son estado vigente;
  se enlazan desde la nota de decisión o el documento que los cita, no
  directamente como si fueran actuales.
- Los cambios de estructura de esta carpeta se anotan en
  [`handoff.md`](handoff.md).
