# Documentación de OpenTemplates

Índice de `docs/`. Para instalar, arrancar y entender el producto, empieza por el
[`README.md`](../README.md) de la raíz.

## Estado y seguimiento

| Documento | Para qué |
|---|---|
| [`handoff.md`](handoff.md) | Estado **vigente** por áreas: contextos y perfiles, workspaces, features, chat, inspector, preview, ajustes y plataforma |
| [`estado-plan-paridad.md`](estado-plan-paridad.md) | Cierre del plan de paridad: 15/15 features entregadas y lo que queda de verdad (verificación, release, dependencias) |
| [`historial-entregas.md`](historial-entregas.md) | Cronología de entregas y PRs; solo crece, no se reescribe |
| [`verificacion-manual-paridad.md`](verificacion-manual-paridad.md) | Checklist reproducible de lo que necesita app, Wayland, `opencode` y GitHub reales |

## Verificación, seguridad y calidad

| Documento | Para qué |
|---|---|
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

## Producto y operación

| Documento | Para qué |
|---|---|
| [`analisis-openchamber-opencode-desktop.md`](analisis-openchamber-opencode-desktop.md) | Análisis de OpenChamber/OpenCode Desktop y origen del plan de paridad |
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
- Los cambios de estructura de esta carpeta se anotan en
  [`handoff.md`](handoff.md).
