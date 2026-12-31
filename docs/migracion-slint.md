# Migración de la UI a Rust + Slint

Decidido tras medir el contador mínimo (ver `/tmp/opencode/bench/REPORT.md`):
Slint con renderer software dejó el PSS en ~9 MB (Tauri ~142 MB), y con
femtovg en ~34 MB. La app React actual se mantiene funcionando mientras se
construye la nueva UI en paralelo.

## Licencia

Slint 1.19 se distribuye bajo GPL-3.0, Slint Royalty-free 2.0 (gratis para
apps de escritorio/móvil/web a cambio de atribución con `AboutSlint` o badge)
o licencia comercial. El repo es MIT; se puede usar la Royalty-free 2.0
manteniendo la atribución correspondiente (p. ej. `AboutSlint` en un diálogo
"Acerca de").

## Alcance real

- Frontend actual: ~51.600 líneas TS/TSX de producción (284 ficheros, 56
  componentes, 37 hooks) + ~44.000 de tests.
- Backend Rust actual (`src-tauri`): ~22.100 líneas y ~50 comandos Tauri.
- La lógica de dominio en TS (workspaces, features, chat, perfiles, race…)
  también se migra a Rust: Slint solo cubre presentación.
- Piezas problemáticas para Slint: markdown/código resaltado, terminal (hace
  falta `portable-pty` + emulador de terminal tipo `vt100`/`alacritty_terminal`
  pintado en Slint), preview HTML (Slint no tiene motor web; opciones: abrir en
  navegador/visor externo o incrustar WebView solo para el preview).

## Plan por fases

0. **Esqueleto Slint** (`../OpenTemplatesSlint/`, proyecto hermano fuera del repo) — hecho: ventana 1200×820, tokens del tema
   `dark`/acento `verde`, sidebar 272px con marca, botón primario, campo de
   búsqueda, lista de workspaces y main con cabecera/tarjeta y formulario.
   Datos mock en Rust con callbacks de selección y creación.
   - Features de Slint: `default-features = false` + `std`, `backend-winit`,
     `renderer-femtovg`, `compat-1-2`. Perfil release con `opt-level = "z"`,
     `lto`, `strip`, `panic = "abort"`.
   - Ejecutar: `cd /home/alukard/Documentos/OpenTemplatesSlint && cargo run`.
   - Núcleo Rust: `src/core/` va recibiendo copias de módulos de
     `OpenConfApp/src-tauri/src` (original intacto). Ya están copiados y
     adaptados (sin `tauri`) todos los módulos de lógica: `process`,
     `resources`, `model`, `issue`, `config`, `library`, `profiles`, `store`,
     `catalog_http`, `catalog_store`, `artifacts`, `bootstrap`,
     `bootstrap_candidates`, `context`, `context_gc`, `feature_delete`,
     `features`, `gh`, `git`, `preview`, `preview_proxy`, `server`, `state`,
     `context_lifecycle`, `runner`, `feature_runner`, `skill_catalog`,
     `mcp_catalog` y `plugin_catalog`, con sus tests y tests añadidos para
     `model`, `catalog_store`, `session_files` y `settings`. También están
     portados los antiguos comandos Tauri en `src/core/commands/` como casos de
     uso sin `tauri` (reciben `&AppState`; el diálogo nativo de ficheros de
     sesión queda para la UI, que pasa la ruta elegida a `begin_session_file`).
     En P3 el panel de archivos abre el diálogo nativo con `rfd` 0.18
     (`default-features = false`, features `xdg-portal` + `wayland`, sin GTK)
     usando `pick_file` (`.json`) y `save_file` (`.json`/`.md`); la ruta elegida
     pasa por `begin_session_file` con tickets de un solo uso y confirmación de
     sobrescritura, y el campo de ruta absoluta queda como fallback si el
     diálogo no está disponible o falla.
1. **Núcleo Rust compartido**: extraer de `src-tauri` un crate de lógica pura
   (config, perfiles, catálogos, procesos, git/gh, workspace server, preview
   proxy) y dejar los comandos Tauri como adaptadores finos. Portar los casos
   de uso de `src/domain` con sus tests a Rust.
2. **Shell conectada**: boot real, lista de workspaces y perfiles, notificaciones.
3. **Workspace y feature**: vista principal, sesiones, chat, diffs, archivos,
   delegaciones, race.
4. **Ajustes y overlays**: settings (apariencia, tipografía, atajos, perfiles,
   librerías), diálogos, command palette, menús contextuales.
5. **Piezas complejas**: markdown/chat con streaming, terminal, preview, media.
6. **Empaquetado y retirada de Tauri** cuando la paridad esté verificada.

## Estado

- [x] Fase 0: esqueleto Slint compilando y ejecutándose.
- [x] Fase 1: núcleo Rust compartido (backend Tauri y dominio TS portados).
- [x] Fase 2: shell conectada.
- [x] W9b (overlays y notificaciones): las confirmaciones comparten un único
  modal con backdrop y cierre con Escape (`src/app/overlays.rs` y propiedades
  `overlay-*` de Slint), incluidas las de borrado de repositorio, perfil,
  subperfil, contextos y feature, sobrescritura de fichero de sesión, commit
  incompleto y acciones de race; Ajustes también se cierra con Escape. Los
  errores y el fin de tareas se muestran en toasts in-app persistentes con
  botón «Descartar» (`src/app/notifications.rs`). Como `notify-rust` 4.19 ya
  está disponible offline, el ajuste «Notificaciones nativas» envía además una
  notificación de escritorio; si falla o está desactivado, quedan el toast y el
  banner existente como fallback.
- [x] W10 (empaquetado, atribución y paridad): diálogo «Acerca de» en Slint
  (`src/app/about.rs`, modal con `AboutSlint`, versión `0.2.4`, licencia MIT y
  atribución Slint 1.19.1 Royalty-free 2.0/GPL-3.0) accesible desde el
  encabezado de Ajustes y desde la paleta (`app.about`). Verificado
  `cargo build --release --offline` (binario `target/release/opentemplates-ui`,
  ~19 MB), `cargo build --offline` y `cargo test --offline` (992 + 4 tests; P3 añadió
  el diálogo nativo de ficheros de sesión con `rfd` y su fallback manual).
  Documentados el empaquetado pendiente (iconos, `.desktop`, `.deb`/AppImage,
  macOS/Windows, CI) en [`docs/empaquetado-slint.md`](empaquetado-slint.md) y
  la paridad/diferencias en [`docs/paridad-slint.md`](paridad-slint.md).
  P4 (handlers de paleta) conectó crear/borrar workspace, exportar sesión
  JSON/Markdown, objetivo persistente, parar turno y panel de sesiones; solo
  `panel.toggle` queda deshabilitado con motivo (no hay inspector lateral en
  Slint) y el bucle automático de objetivos no está cableado.
- [x] Fase P (P1–P5), pendientes previos a la retirada de Tauri:
  - P1: `LICENSE` MIT en la raíz, iconos en `packaging/icons/` y
    `packaging/opentemplates.desktop` validado con `desktop-file-validate`.
  - P2: `packaging/build-deb.sh` reproducible/offline (`.deb` con binario,
    `.desktop`, iconos, copyright MIT y `Depends` calculado) y
    `.github/workflows/ci.yml` (tests/build release offline con `--locked` y
    `.deb` como artefacto, sin releases).
  - P3: diálogo nativo de ficheros de sesión con `rfd` 0.18 (`xdg-portal` +
    `wayland`, sin GTK), tickets de un solo uso, confirmación de sobrescritura
    y fallback manual.
  - P4: handlers de paleta conectados (crear/borrar workspace, exportar sesión
    JSON/Markdown, objetivo, parar turno, panel de sesiones); `panel.toggle`
    deshabilitado con motivo.
  - P5: creada la checklist de verificación manual
    [`docs/verificacion-manual.md`](verificacion-manual.md) y actualizados
    paridad/empaquetado; **su ejecución real con GUI, `opencode`/`git`/`gh` y
    el `.deb` instalado sigue pendiente**. La retirada de
    Tauri/`../OpenConfApp` también queda pendiente; sigue sin tocarse.

  Verificado en P5 con `cargo test --offline` (992 de librería + 4 de binario,
  3 ignorados) y `cargo build --offline`.

Plan detallado de tareas pequeñas para lanzar en sesiones nuevas:
[`docs/plan-migracion-slint.md`](plan-migracion-slint.md).
