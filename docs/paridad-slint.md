# Paridad de la UI Slint respecto a la app original

Instantánea de lo migrado a Rust + Slint (tareas T1–T8, D1–D9c, W1–W10 y
P1–P7) y de lo que queda pendiente respecto a `../OpenConfApp` (React + Tauri).

**Estado del repositorio:** la migración Rust + Slint sustituye al código
React + Tauri en `RoberPombo/OpenTemplates` (ramas `main` y `develop`, con
`main` como rama por defecto). La app original queda solo como referencia
local en `../OpenConfApp`; no se mantiene retrocompatibilidad ni migración de
datos/updater de la app antigua.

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
| Ajustes visuales, atajos, paleta, menús contextuales | Hecho (P4) | Conectado a `core/domain/theme` y `core/domain/palette`; handlers de crear/borrar workspace, exportar sesión JSON/Markdown, objetivo, parar turno y panel de sesiones. `panel.toggle` abre/cierra el inspector lateral tipo dock en Slint |
| Overlays, confirmaciones y notificaciones nativas | Hecho | Modal único con Escape; toast in-app persistente + notificación de escritorio con fallback (`notify-rust` 4.19) |
| Diálogo «Acerca de» y atribución Slint | Hecho (W10) | `AboutSlint` + versión de app `0.3.0`, licencia MIT y texto de licencia Slint 1.19.1 (Royalty-free 2.0 / GPL-3.0); accesible desde el encabezado de Ajustes y desde la paleta («Acerca de OpenTemplates») |

### Empaquetado y documentación (P1–P7)

| Área | Estado | Notas |
| --- | --- | --- |
| `LICENSE` MIT en la raíz | Hecho (P1) | Mismo texto que la app original |
| Iconos propios (PNG 32/128/256/512, `.ico`, `.icns`) | Hecho (P1) | `packaging/icons/`, copiados de `../OpenConfApp` sin tocar el original |
| Fichero `.desktop` | Hecho (P1) | `packaging/opentemplates.desktop`, validado con `desktop-file-validate` |
| Paquete `.deb` Linux reproducible | Hecho (P2) | `packaging/build-deb.sh` genera `target/dist/opentemplates_0.3.0_<arch>.deb` offline con binario, `.desktop`, iconos, copyright MIT y `Depends` calculado por `ldd` + `dpkg-query`; verificado en local con `--info`/`--contents` |
| CI | Hecho (P2 + portado de Tauri) | `.github/workflows/ci.yml` en PRs a `main`/`develop`: tests, clippy y build release offline con `--locked`, sin empaquetar ni publicar artefactos; sin releases ni firma. Además `codeql.yml` (Rust y JavaScript), `security-audit.yml` (`cargo audit` semanal), `dependabot.yml` y `sync-develop.yml` |
| Scripts macOS/Windows | Hecho (P6) | `packaging/build-macos.sh` (`.app` + `.dmg`), `packaging/build-windows.ps1` + NSIS (`.exe`) y dependencias por target en `Cargo.toml`/terminal; solo verificado en Linux que compila el núcleo, no ejecutados en macOS/Windows reales |
| Release automática multiplataforma | Hecho (P7 + portado de Tauri) | `release-please.yml` corre al empujar a `main` y, al mergear el PR de release, crea tag `vX.Y.Z` y draft de release; el tag `v*.*.*` dispara `release.yml` (permisos `contents: read` salvo el job de release con `contents: write`): matriz Linux/macOS/Windows con `build-deb.sh`/`build-macos.sh`/`build-windows.ps1` (NSIS vía Chocolatey) sube solo `.deb`, `.dmg` y `.exe` NSIS con `actions/upload-artifact@v4`, y un job final los adjunta al draft con `gh release upload` y publica con `gh release edit --draft=false`; sin firmar/notarizar y sin tocar `../OpenConfApp` |
| Updater | Hecho | `core/updater.rs` consulta `releases/latest` de GitHub al arrancar y desde «Acerca de» → **Buscar actualizaciones**; si hay versión nueva abre un modal con notas, **Más tarde** y **Actualizar ahora**, que descarga el instalador de la plataforma (`.deb`/`.dmg`/`_setup.exe`) a la carpeta temporal y lo lanza con `xdg-open`/`open`/el propio `.exe`; los fallos del chequeo automático son silenciosos y no se verifica firma del binario |
| Verificación manual | Checklist lista, ejecución pendiente (P5) | [`docs/verificacion-manual.md`](verificacion-manual.md) cubre arranque/migración, workspaces, repos, perfiles, ajustes, contextos, archivos de sesión, git/PR, chat/streaming, features/coordinador/delegaciones/race, terminal, preview/media, atajos/paleta/handlers, overlays/notificaciones y `.deb` instalado; **no se ha ejecutado la pasada real completa** |
| Paridad y empaquetado documentados | Hecho (P5/P7) | Este documento, [`docs/empaquetado-slint.md`](empaquetado-slint.md) y [`docs/migracion-slint.md`](migracion-slint.md) actualizados con P1–P7 y lo pendiente |

## Lo pendiente y diferencias conocidas

1. **Retirada de Tauri / `../OpenConfApp`: hecha en el repositorio.** El
   repositorio remoto ya contiene solo la app Rust + Slint; el proyecto local
   original no se modifica y no se migran sus datos, workflows ni updater.
2. **Empaquetado y publicación:** P1–P2 cerraron `LICENSE`, iconos,
   `.desktop`, `.deb` y CI de Linux; P6 añadió scripts y compatibilidad para
   macOS (`.dmg`) y Windows (instalador NSIS `.exe`); P7 añadió el workflow de
   release multiplataforma que adjunta `.deb`, `.dmg` y `.exe` a la GitHub
   Release, y el pipeline se completó con release-please al mergear en `main`,
   `sync-develop`, CodeQL, `cargo audit` semanal y Dependabot. AppImage queda
   descartado por decisión de la fase 4b.
   El updater queda resuelto sin Tauri: comprueba `releases/latest` al
   arrancar y bajo demanda, descarga el instalador de la plataforma y lo lanza
   (sin firma ni verificación de integridad). Siguen pendientes la
   firma/notarización (Gatekeeper/Authenticode), la ejecución real del workflow
   en GitHub Actions, la prueba del updater contra una release publicada y la
   prueba de los artefactos en máquinas/VM limpias (bloque 13 de la checklist
   para el `.deb`). Detalle en [`docs/empaquetado-slint.md`](empaquetado-slint.md).
3. **Verificación manual end-to-end pendiente de ejecutar:** P5 creó la
   checklist práctica en [`docs/verificacion-manual.md`](verificacion-manual.md),
   pero no se ha repetido en esta sesión la pasada real con GUI (Wayland/X11),
   `opencode`, `git`/`gh` y el `.deb` instalado. Los tests automáticos
   (`cargo test --offline`: 992 de librería + 4 de binario en verde, 3
   ignorados) y los builds (`cargo build --offline` y `--release --offline`)
   pasan.
4. **Diálogo nativo de ficheros con dependencia del escritorio:** P3 integró
   `rfd` (`xdg-portal` + `wayland`) y el fallback al campo de ruta manual; en
   Linux el diálogo requiere sesión D-Bus/portal (o backend equivalente). Si
   no está disponible, la importación/exportación sigue funcionando escribiendo
   la ruta absoluta en el campo.
5. **Preview sin motor web incrustado:** Slint no tiene webview; el preview
   usa proxy loopback + selector y apertura en navegador externo. La fase 2
   (screenshot/consola/HMR) no estaba autorizada en el plan original.
6. **Paleta conectada (P4) con un handler no aplicable:** el catálogo del
   dominio se muestra y los handlers de `SUPPORTED_HANDLERS` se ejecutan,
   incluidos crear y eliminar workspace (con confirmación y doble confirmación
   en worktree sucio), exportar sesión JSON/Markdown (`rfd` + tickets de
   `session_files`), objetivo persistente de sesión, parar turno, panel de
   sesiones. El inspector lateral tipo dock (Resumen, Contexto, Cambios, Ficheros, Logs,
   Media, Terminal y Vista) se abre y cierra con `panel.toggle` / `panel.close`.
   El objetivo se puede definir, editar, guardar y quitar por sesión,
   pero el bucle automático de evaluación de turnos de la app original no está
   cableado en Slint (sí la lógica pura en `core/domain/chat/goals`). El resto
   de handlers del catálogo mantiene su motivo visible cuando no aplica.
7. **Diferencias de producto heredadas del plan original:** OAuth de MCP
   remotos, logs en UI y empaquetar `opencode` como sidecar no forman parte de
   esta migración.
8. **Migración de datos real:** `migrate_legacy_data_dir` está implementada y
   cubierta con tests temporales; P5 documenta el procedimiento sobre copia de
   perfil, pero en esta sesión no se ha ejecutado contra el directorio real de
   un usuario ni se ha borrado ningún dato legado.

## Criterio para retirar Tauri más adelante

Antes de retirar `../OpenConfApp` hará falta, como mínimo:

- ejecutar la pasada real de [`docs/verificacion-manual.md`](verificacion-manual.md)
  con GUI (Wayland/X11), `opencode`, `git`/`gh` y el `.deb` instalado en un
  entorno limpio, y corregir las incidencias encontradas;
- completar la firma y notarización de los artefactos `.deb`/`.dmg`/`.exe`,
  probar el updater contra una release real y probar los tres artefactos en
  máquinas limpias (Linux X11/Wayland, macOS y Windows);
- comprobar la migración de datos sobre una copia de un perfil real (bloque 1
  de la checklist), sin tocar los datos originales.

Hasta entonces ambas apps coexisten y `../OpenConfApp` no se toca.
