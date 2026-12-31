# Plan de migración a Slint — tareas pequeñas

Cada tarea está pensada para ejecutarse en **una sesión nueva** sobre
`main`, con su propio commit. Orden recomendado: primero el shell conectado
(T), luego el dominio TS a Rust (D) que necesite cada vista, y por último las
vistas complejas (W). La app React/Tauri original (`../OpenConfApp`) no se toca.

## Protocolo para cada sesión

1. Leer `docs/migracion-slint.md` y este plan. No tocar `../OpenConfApp`.
2. Mantener el núcleo sin `tauri`: lógica y tests en `src/core/**`, pegamento
   de UI en `src/app/**` o `src/main.rs`.
3. Copiar/adaptar, nunca reescribir de cero sin motivo; añadir tests de lo
   nuevo. Los estilos no tienen que ser idénticos.
4. Verificar con `cargo test --offline` y `cargo build --offline`.
5. Commit atómico con mensaje claro; anotar la tarea completada en este plan.

## Fase 2 — Shell conectada (T)

- [x] **T1 — Boot real y lista de workspaces**
  - Portar a `src/core/boot.rs` (o similar) la resolución del data dir
    (`com.alukard.opentemplates`) y `migrate_legacy_data_dir` desde
    `com.alukard.openconf`, con tests temporales.
  - Crear runtime Tokio + `Arc<AppState>` en `src/app/` (o `src/runtime.rs`),
    lanzar `context_lifecycle::supervise`, cargar `commands::library::bootstrap`.
  - Conectar `src/main.rs` a la lista real de workspaces (nombre, detalle de
    modo/rama/estado, activo si hay servidor) y al `selected-index`.
  - Tests de mapeo `Bootstrap -> WorkspaceItem`; comprobar que compila y corre.

- [x] **T2 — Puente UI ↔ Tokio, errores y notificaciones**
  - Pequeño `UiBridge`/runtime de acciones asíncronas que actualice propiedades
    Slint solo en el hilo de UI (weak handle, oneshot/canal).
  - Mostrar `notices`/`error` del bootstrap y errores de acciones en un banner
    o toast de Slint; tests de la reducción de estado.

- [x] **T3 — Crear workspace adhoc**
  - Conectar el formulario de creación a `commands::workspaces::create_workspace`
    en modo `adhoc` (ruta canónica), refrescar lista y seleccionar el nuevo.
  - Validar entrada vacía/carpeta inválida; test del flujo con data dir temporal.

- [x] **T4 — Repos: alta, listado y borrado**
  - UI de repositorios con `list_repos`, `add_repo`, `remove_repo`,
    `update_repo_profile`; tests de casos de error.
  - Crear workspace `principal`/`worktree` desde un repo y elegir perfil del repo.

- [x] **T5 — Arrancar/parar workspace y log**
  - Conectar `start_workspace`, `stop_workspace`, `workspace_status` y
    `workspace_log`; indicador de arrancando/activo/suspendido.
  - Tests de mapeo de estado y del refresco de la lista.

- [x] **T6 — Ajustes globales**
  - Pantalla de ajustes con `get_settings`/`save_settings` (raíz de worktrees,
    minutos de inactividad); tema oscuro/claro según tokens existentes.
  - Tests de validación ya existentes + mapeo a Slint.

- [x] **T7 — Perfiles y subperfiles**
  - Listado y CRUD básico de perfiles/subperfiles con
    `commands::profiles::*`, edición de AGENTS.md de máquina/repo/perfil.
  - Tests de persistencia y validación.

- [x] **T8 — Contextos y limpieza**
  - Mostrar `context_runtime_status`, gestionar lease y `context_candidates` /
    `delete_contexts` con confirmación; tests de casos bloqueados.

## Fase 1 (resto) — Dominio TS a Rust (D)

- [x] **D1 — Shared**: `collections`, `format`, `paths`, `url`, `errors` y sus
  tests portados desde `src/domain/shared` y `src/domain/__tests__/shared.test.ts`.
- [x] **D2 — Tema y tipografía**: `theme/themes.ts`, `theme/typography.ts` →
  `core/domain/theme` con tests; tokens usados por Slint.
- [x] **D3 — Workspace domain**: `workspace/{labels,navigation,wizard,config,git,changes,grouping,pullRequest}.ts`
  a `core/domain/workspace.rs` (o submódulos) con tests de sus `__tests__`.
- [x] **D4 — Features (modelo y flujo)**: `features/{model,flow,steps,provision,issue,bootstrap}.ts`
  + use cases `CreateWorkspace`, `StartFeature`, `RepairWorkspace`, `DeleteFeature`.
- [x] **D5 — Features (planificación)**: `features/{decomposition,coordinator,deletion}.ts`,
  `LaunchStep`, `AdvanceStep`, `ApproveDecomposition`, `LaunchCoordinator`.
- [x] **D6 — Chat (estado)**: `chat/{messages,selection,inbox,todos,goals,forms,permissions}.ts`
  a Rust con tests de `chatMessages`, `inbox`, `goals`, `forms`, `permissions`, `todos`.
- [x] **D7a — Chat (stream y export)**: `chat/{stream,markdownExport,media,revert,sessions}.ts`
  con tests portados.
- [x] **D7b — Chat (resto)**: `chat/{summary,usage,transfer,logs,notifications,mcp}.ts`
  con tests portados.
- [x] **D8 — Catálogos y perfiles (lógica UI)**: `profiles/{codeMode,providerDiscovery}.ts`,
  `catalog/*.ts` y use cases de catálogos que aún no estén en Rust.
- [x] **D9a — Palette y contextos**: `palette/*`, `contexts/gc.ts` con tests.
- [x] **D9b — Race y preview**: `race/*`, `preview/element.ts` con tests.
- [x] **D9c — Delegación y terminal**: `delegation/delegation.ts`,
  `terminal/terminals.ts` con tests.

## Fase 3 — Workspace, features y piezas complejas (W)

- [x] **W1 — Vista de workspace y archivos**: layout principal con pestañas,
  inspector de ficheros de sesión (`session_files`, permisos de exhibición) y
  estados vacíos. Sin diálogo nativo del sistema: campo de ruta absoluta,
  tickets de un solo uso, confirmación de sobrescritura y `.json`/`.md`.
- [x] **W2 — Cambios/git**: `git_status`, `git_diff`, stage/unstage/commit,
  commits, push, merge de worktree y panel de pull request/gh.
- [x] **W3 — Sesiones y chat básico**: listar/crear sesiones, enviar mensaje,
  historial, permisos/formularios; tests de cliente servidor opencode.
- [x] **W4 — Streaming y markdown**: cliente SSE/streaming, render markdown y
  bloques de código en Slint (o parser + widget propio), tests de parser.
- [x] **W5 — Features en UI**: listado/editor, artefactos, provisión, pasos,
  instrucciones, borrado con preview; conectar casos de uso D4/D5.
- [x] **W6 — Coordinador, delegaciones y race**: paneles y diálogos, tests de
  serialización/estado de race.
- [x] **W7 — Terminal**: PTY (`portable-pty`) + emulador (`vt100` o similar)
  pintado en Slint; tests de parseo de salida.
- [x] **W8 — Preview y media**: proxy de preview con selector, abrir en
  navegador externo, imágenes/media en Slint.
- [x] **W9a — Ajustes de apariencia, tipografía, atajos y palette**:
  settings visuales, command palette, menús contextuales y atajos conectados a
  `core/domain/theme`, `core/domain/palette`.
- [x] **W9b — Diálogos y notificaciones**: overlays/modales restantes y
  notificaciones nativas con fallback al banner.
- [x] **W10 — Empaquetado y retirada de Tauri**: builds por plataforma,
  atribución `AboutSlint` (licencia Royalty-free 2.0), migración de datos y
  verificación de paridad antes de retirar la app React/Tauri.
  - Hecho: diálogo «Acerca de» (Ajustes/paleta) con `AboutSlint` y atribución
    de licencia, `cargo build --release --offline` verificado, y docs
    `docs/empaquetado-slint.md` y `docs/paridad-slint.md`.
  - Pendiente fuera de esta sesión: la retirada efectiva de Tauri/OpenConfApp
    (el proyecto `../OpenConfApp` no se toca), iconos/metadatos/CI y la
    verificación manual de paridad; ver `docs/paridad-slint.md`.

## Fase 4 — Pendientes antes de validar y retirar Tauri (P)

La retirada de Tauri/`../OpenConfApp` queda fuera de esta fase; solo se hace
cuando la app nueva esté validada. Estas tareas cierran las diferencias
conocidas de `docs/paridad-slint.md` y el empaquetado mínimo.

- [x] **P1 — Licencia, iconos y `.desktop`**
  - Añadido `LICENSE` MIT en la raíz (mismo texto que `../OpenConfApp/LICENSE`).
  - Copiados explícitamente los iconos necesarios desde
    `../OpenConfApp/src-tauri/icons` a `packaging/icons/` (32, 128, 128@2x,
    icon.png, icon.ico, icon.icns), sin tocar el original.
  - Versionado `packaging/opentemplates.desktop` y validado con
    `desktop-file-validate`; documentado su uso en `docs/empaquetado-slint.md`.

- [x] **P2 — Empaquetado Linux y CI**
  - Creado `packaging/build-deb.sh` reproducible: compila release offline
    (`--locked`), genera el árbol con binario, `.desktop`, iconos en
    `hicolor`, copyright MIT y `DEBIAN/control` (versión, arquitectura del
    host, dependencias calculadas con `ldd` + `dpkg-query` más EGL/GL/X11/
    Wayland) y construye `target/dist/opentemplates_0.2.4_amd64.deb` con
    `dpkg-deb`; verificado en local con `--info`/`--contents`.
  - Añadido `.github/workflows/ci.yml` (Ubuntu): `cargo fetch --locked`,
    `cargo test --offline --locked`, `cargo build --release --offline --locked`,
    empaquetado `.deb` y subida como artefacto, sin publicar releases.
  - Documentados el script/CI y AppImage/macOS/Windows como pendientes en
    `docs/empaquetado-slint.md`.

- [x] **P3 — Diálogo nativo de ficheros de sesión**
  - Añadido `rfd` 0.18 con `default-features = false` y features
    `xdg-portal` + `wayland` (compila offline con la caché local; sin GTK).
  - Los botones de importar/exportar abren `pick_file` (`.json`) o `save_file`
    (`.json`/`.md` según el formato) en un hilo bloqueante; la ruta elegida
    pasa por `begin_session_file` vía el puente y conserva tickets de un solo
    uso, confirmación de sobrescritura y errores en banner.
  - El campo de ruta absoluta queda como fallback si el diálogo no está
    disponible o falla; tests de resolución de ruta, filtros y ticket de un
    solo uso (`src/app/session_files.rs`).

- [x] **P4 — Handlers pendientes de la paleta**
  - Conectados en `src/app/palette.rs::SUPPORTED_HANDLERS`, `src/app/bridge.rs`
    y `src/main.rs`: `workspace.create` (abre el alta), `workspace.delete`
    (confirmación común, segunda confirmación si el worktree está sucio y
    borrado con `commands::workspaces::delete_workspace`; también en el menú
    contextual del workspace), `session.export` y `session.export-markdown`
    (exporta la sesión activa con `GET /api/experimental/session/{id}/export`,
    saneado de dominio, JSON versionado o Markdown, diálogo `rfd` y tickets de
    `session_files`, con confirmación de sobrescritura y fallback manual),
    `session.stop` (interrumpe el turno en `POST /api/session/{id}/interrupt`,
    pausa el objetivo activo y limpia el stream local), `session.goal` (editor
    del objetivo persistente por sesión en `goals.json` usando
    `create_goal`/`edit_goal`), y `panel.sessions` (muestra/oculta el historial
    de sesiones en el chat).
  - `panel.toggle` queda registrado como handler deshabilitado con motivo
    explícito (`DISABLED_HANDLERS`): la UI Slint actual usa pestañas fijas y no
    tiene inspector lateral plegable. `session.stop`, `session.export*` y
    `session.goal` se restringen dinámicamente al turno en curso y a la sesión
    activa.
  - Tests de disponibilidad/despacho, restricciones dinámicas, atajos,
    overlays, exportación/objetivos y clientes HTTP; paridad actualizada.

- [x] **P5 — Verificación manual y paridad final**
  - Creada `docs/verificacion-manual.md` con checklist ordenada de prueba real
    (arranque/data dir y migración sobre copia, workspaces/repos/perfiles/
    subperfiles, ajustes y apariencia, contextos, archivos de sesión con
    diálogo nativo, git/PR, sesiones/chat/streaming/markdown,
    features/pasos/coordinador/delegaciones/race, terminal, preview/media,
    atajos/paleta/handlers, overlays/notificaciones nativas y `.deb`
    instalado), con pasos, resultado esperado y casilla por bloque.
  - Actualizados `docs/paridad-slint.md`, `docs/empaquetado-slint.md` y
    `docs/migracion-slint.md` con lo cerrado en P1–P4 y lo que sigue
    pendiente (AppImage/macOS/Windows, release/updater, ejecución real de la
    checklist, retirada de Tauri). La pasada manual completa queda pendiente de
    ejecutar; `../OpenConfApp` permanece intacto.

## Fase 4b — Binarios por plataforma (Linux .deb, macOS y Windows)

Decisión: en Linux el artefacto es `.deb` (no se hace AppImage). La retirada de
Tauri sigue fuera de esta fase.

- [x] **P6 — Compatibilidad multiplataforma y scripts nativos**
  - `Cargo.toml` con dependencias por target: `libc` solo Unix; `rfd` con
    `xdg-portal` + `wayland` solo en Linux; `notify-rust` con `z` solo en
    Linux (en macOS/Windows sin features de Linux).
  - `src/core/terminal.rs` usa `$SHELL`/`/bin/sh` en Unix y
    `%COMSPEC%`/`cmd.exe` en Windows; helpers y tests de PTY bajo `cfg(unix)`.
    `src/main.rs` aplica `windows_subsystem = "windows"` en release.
  - Añadido `packaging/build-macos.sh`: compila release offline, monta
    `target/dist/OpenTemplates.app` (`Info.plist`, binario, `AppIcon.icns`) y
    genera `target/dist/OpenTemplates_<version>_macos_<arch>.dmg` con
    `hdiutil` (o `.zip` si no está disponible).
  - Añadidos `packaging/build-windows.ps1`, plantilla NSIS
    `packaging/windows/installer.nsi` y `packaging/windows/AVISO.txt`: compila
    release offline, prepara carpeta portable interna y genera el instalador
    `.exe` con `makensis` + `packaging/icons/icon.ico` (o `.zip` con
    `Compress-Archive` si falta `makensis`).
  - `packaging/build-deb.sh` se mantiene como artefacto Linux (`.deb`, sin
    AppImage); `docs/empaquetado-slint.md` actualizado con scripts, artefactos
    y lo no verificable en Linux. Verificado en Linux con `cargo test --offline`,
    `cargo build --offline`, `bash -n` de scripts y regeneración del `.deb`;
    `../OpenConfApp` intacto.

- [x] **P7 — Workflow de release multiplataforma**
  - Añadido `.github/workflows/release.yml` con `workflow_dispatch` y tags
    `v*`, `permissions: contents: read` global y `contents: write` solo en el
    job de release, y matriz Linux/macOS/Windows. Linux instala
    `build-essential`, `pkg-config`, `libfontconfig1-dev` y `libfreetype6-dev`
    y ejecuta `packaging/build-deb.sh`; macOS ejecuta
    `packaging/build-macos.sh`; Windows instala NSIS con Chocolatey y ejecuta
    `packaging/build-windows.ps1`.
  - Cada runner hace `cargo fetch --locked` y sube solo su artefacto final con
    `actions/upload-artifact@v4`: `.deb` Linux, `.dmg` macOS y `.exe` NSIS
    Windows (sin `.zip` portables ni AppImage). En tags `v*`, el job `release`
    descarga los artefactos y los adjunta a la GitHub Release con
    `softprops/action-gh-release@v2`, sin firmar/notarizar y sin tocar
    `../OpenConfApp`. `ci.yml` se mantiene.
  - Actualizados `docs/empaquetado-slint.md` y `docs/paridad-slint.md` con el
    workflow, artefactos y pendientes (firma/notarización, updater, ejecución
    real en Actions y prueba en máquinas limpias). Verificado en Linux con
    `cargo test --offline`, `cargo build --offline` y validación YAML.
