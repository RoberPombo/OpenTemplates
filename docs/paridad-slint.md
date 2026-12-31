# Paridad de la UI Slint respecto a la app original

Instantánea de lo migrado a Rust + Slint (tareas T1–T8, D1–D9c y W1–W10) y de
lo que queda pendiente respecto a `../OpenConfApp` (React + Tauri).

**Decisión explícita:** la retirada de Tauri / `../OpenConfApp` **no se hace en
esta sesión**. La app original sigue intacta y funcionando en paralelo; este
documento solo verifica el estado de paridad y deja documentado lo que falta
antes de retirarla.

## Lo migrado

### Núcleo y shell (T1–T8, D1–D9c)

| Área | Estado | Dónde / notas |
| --- | --- | --- |
| Dominio shared (colecciones, formato, rutas, URL, errores) | Migrado con tests | `src/core/domain/shared` |
| Tema y tipografía | Migrado con tests | `src/core/domain/theme`, tokens aplicados en Slint |
| Dominio workspace (etiquetas, navegación, wizard, config, git, cambios, agrupación, PR) | Migrado con tests | `src/core/domain/workspace` |
| Features (modelo, flujo, pasos, provisión, issue, bootstrap, descomposición, coordinador, borrado) y casos de uso | Migrado con tests | `src/core/domain/features`, `src/core/commands/features.rs` |
| Chat (mensajes, selección, inbox, todos, objetivos, formularios, permisos, stream, export, media, revert, sesiones, resumen, uso, transferencia, logs, notificaciones, MCP) | Migrado con tests | `src/core/domain/chat` |
| Catálogos y perfiles (code mode, discovery de proveedores, skills/MCP/plugins) | Migrado con tests | `src/core/domain/profiles`, `src/core/domain/catalog`, `src/core/*_catalog.rs` |
| Paleta, atajos y contextos (GC) | Migrado con tests | `src/core/domain/palette`, `src/core/domain/contexts` |
| Race, preview, delegación y terminal | Migrado con tests | `src/core/domain/race`, `preview`, `delegation`, `terminal` |
| Boot real, data dir `com.alukard.opentemplates` y migración de legado `com.alukard.openconf` | Migrado con tests temporales | `src/core/boot.rs` |
| Backend sin `tauri` (comandos como casos de uso sobre `&AppState`) | Migrado con tests | `src/core/commands/*` |

### UI Slint (W1–W10)

| Área | Estado | Notas |
| --- | --- | --- |
| Ventana principal, pestañas y estados vacíos | Hecho | Layout sidebar + main, tokens de tema |
| Workspaces: listar, crear `adhoc`/repo, seleccionar | Hecho | Conectado al bootstrap y a `AppState` |
| Repositorios: alta, listado, borrado, perfil | Hecho | Confirmación en modal común |
| Arranque/parada de workspace y log | Hecho | Estados arrancando/activo/parado/suspendido |
| Ajustes globales, apariencia y tipografía | Hecho | Persistencia y refresco del bootstrap; previsualización |
| Perfiles, subperfiles y AGENTS.md | Hecho | CRUD y edición de instrucciones |
| Contextos y limpieza/GC | Hecho | Runtime, lease, candidatos y borrado con confirmación |
| Archivos de sesión (`.json`/`.md`) | Hecho (P3) | Diálogo nativo con `rfd` 0.18 (`xdg-portal` + `wayland`, sin GTK) para importar (`.json`) y exportar (`.json`/`.md`); campo de ruta absoluta como fallback si no hay diálogo; tickets de un solo uso y confirmación de sobrescritura |
| Cambios/git y pull request/gh | Hecho | Status, diff, stage/unstage, commit, push, merge de worktree, PR y checks |
| Sesiones y chat | Hecho | Listar/crear sesiones, enviar, historial, permisos y formularios |
| Streaming SSE y render markdown | Hecho | Cliente streaming y bloques de código renderizados en Slint |
| Features en UI | Hecho | Listado/editor, artefactos, provisión, pasos, instrucciones, borrado con preview |
| Coordinador, delegaciones y race | Hecho | Paneles, diálogos y acciones con confirmación |
| Terminal | Hecho | PTY (`portable-pty`) + emulador `vt100` pintado en Slint |
| Preview y media | Hecho con diferencia | Proxy de preview con selector, apertura en navegador externo e imágenes/media en Slint; no hay webview HTML incrustada |
| Ajustes visuales, atajos, paleta, menús contextuales | Hecho (P4) | Conectado a `core/domain/theme` y `core/domain/palette`; handlers de crear/borrar workspace, exportar sesión JSON/Markdown, objetivo, parar turno y panel de sesiones. `panel.toggle` deshabilitado con motivo (sin inspector lateral en Slint) |
| Overlays, confirmaciones y notificaciones nativas | Hecho | Modal único con Escape; toast in-app persistente + notificación de escritorio con fallback (`notify-rust` 4.19) |
| Diálogo «Acerca de» y atribución Slint | Hecho (W10) | `AboutSlint` + versión de app `0.2.4`, licencia MIT y texto de licencia Slint 1.19.1 (Royalty-free 2.0 / GPL-3.0); accesible desde el encabezado de Ajustes y desde la paleta («Acerca de OpenTemplates») |

## Lo pendiente y diferencias conocidas

1. **Retirada de Tauri / `../OpenConfApp`: NO realizada en esta sesión.** No
   se borra ni modifica el proyecto original, ni se migran sus workflows,
   releases, updater ni configuración de empaquetado.
2. **Empaquetado real por plataforma:** faltan iconos, `.desktop`, `LICENSE`
   en la raíz, configuración de `.deb`/AppImage/`.app`/instalador Windows,
   dependencias de sistema del paquete y CI de release. Detalle y propuesta en
   [`docs/empaquetado-slint.md`](empaquetado-slint.md).
3. **Verificación manual end-to-end pendiente:** los tests automáticos
   (`cargo test --offline`: 992 + 4 en verde, 3 ignorados) y los builds
   (`cargo build --offline` y `--release --offline`) pasan, pero no se ha
   repetido en esta sesión el checklist manual con GUI, Wayland/X11 y
   `opencode`/GitHub reales.
4. **Diálogo nativo de ficheros con dependencia del escritorio:** P3 integró
   `rfd` (`xdg-portal` + `wayland`) y el fallback al campo de ruta manual; en
   Linux el diálogo requiere sesión D-Bus/portal o `zenity`. Si no está
   disponible, la importación/exportación sigue funcionando escribiendo la ruta
   absoluta en el campo.
5. **Preview sin motor web incrustado:** Slint no tiene webview; el preview
   usa proxy loopback + selector y apertura en navegador externo. La fase 2
   (screenshot/consola/HMR) no estaba autorizada en el plan original.
6. **Paleta conectada (P4) con un handler no aplicable:** el catálogo del
   dominio se muestra y los handlers de `SUPPORTED_HANDLERS` se ejecutan,
   incluidos crear y eliminar workspace (con confirmación y doble confirmación
   en worktree sucio), exportar sesión JSON/Markdown (`rfd` + tickets de
   `session_files`), objetivo persistente de sesión, parar turno, panel de
   sesiones. Única excepción: `panel.toggle`
   queda deshabilitado con motivo explícito porque la UI Slint usa pestañas
   fijas y no tiene inspector lateral plegable. El objetivo se puede definir,
   editar, guardar y quitar por sesión, pero el bucle automático de evaluación
   de turnos de la app original no está cableado en Slint (sí la lógica pura en
   `core/domain/chat/goals`). El resto de handlers del catálogo mantiene su
   motivo visible cuando no aplica.
7. **Diferencias de producto heredadas del plan original:** updater y releases
   propias, OAuth de MCP remotos, logs en UI y empaquetar `opencode` como
   sidecar no forman parte de esta migración.
8. **Migración de datos real:** `migrate_legacy_data_dir` está implementada y
   cubierta con tests temporales, pero en esta sesión no se ha ejecutado contra
   el directorio real de un usuario ni se ha borrado ningún dato legado.

## Criterio para retirar Tauri más adelante

Antes de retirar `../OpenConfApp` hará falta, como mínimo:

- completar los metadatos de empaquetado y generar artefactos instalables por
  plataforma;
- ejecutar la verificación manual de paridad con `opencode` real (workspaces,
  features, chat, terminal, preview, git/PR, contextos, notificaciones);
- decidir el mecanismo de actualización y el pipeline de release;
- comprobar la migración de datos sobre una copia de un perfil real.

Hasta entonces ambas apps coexisten y `../OpenConfApp` no se toca.
