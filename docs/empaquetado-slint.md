# Empaquetado de la UI Slint

Este documento describe cómo compilar y empaquetar la app Rust + Slint
(`opentemplates-ui`, versión `0.3.0`) por plataforma con lo que existe hoy en
este repositorio, y qué metadatos faltan antes de publicar artefactos.

## Estado actual del repositorio

- El binario se llama `opentemplates-ui` y se define en `Cargo.toml`
  (`edition = "2024"`, dependencia `slint = 1.19`).
- El perfil release ya está preparado para binarios pequeños:
  `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`,
  `panic = "abort"`.
- **Recursos ya presentes en el repo (P1)**:
  - `LICENSE` en la raíz con la licencia MIT (Copyright (c) 2026 Roberto
    Pombo Otero), mismo texto que la app original.
  - `packaging/opentemplates.desktop` versionado y validado con
    `desktop-file-validate` (usa `Exec=opentemplates-ui %U`,
    `Icon=opentemplates`, `StartupWMClass=OpenTemplates` y categorías
    `Development;Utility;`).
  - Iconos copiados explícitamente desde `../OpenConfApp/src-tauri/icons` a
    `packaging/icons/` sin modificar el proyecto original: `32x32.png`,
    `128x128.png`, `128x128@2x.png` (256×256), `icon.png` (512×512),
    `icon.ico` e `icon.icns`.
- **Empaquetado Linux y CI (P2)**:
  - `packaging/build-deb.sh` compila release offline, genera el árbol del
    paquete y crea el `.deb` con `dpkg-deb` en `target/dist/` (fuera de git).
  - `.github/workflows/ci.yml` se ejecuta en PRs contra `main`/`develop`:
    tests, clippy y build release offline en Ubuntu, sin empaquetar ni subir
    artefactos (el `.deb` se genera en el workflow de release).
- **Diálogo nativo de ficheros (P3)**:
  - `rfd` 0.18 se compila con `default-features = false` y features
    `xdg-portal` + `wayland` (sin GTK); no requiere bibliotecas extra en
    `ldd` ni en el `Depends` del `.deb`.
  - En tiempo de ejecución, el diálogo nativo de importar/exportar necesita
    una sesión D-Bus con portal de escritorio (`xdg-desktop-portal` y su
    backend). El paquete no lo declara como dependencia obligatoria porque la
    app mantiene el campo de ruta absoluta como fallback si el diálogo no está
    disponible o falla.
  - P4 (handlers de paleta) reutiliza el mismo diálogo y tickets de
    `session_files` para exportar la sesión JSON/Markdown, sin cambios en el
    empaquetado.
- **Multiplataforma (P6)**:
  - Dependencias por target en `Cargo.toml`: `libc` solo Unix; `rfd` con
    `xdg-portal` + `wayland` solo en Linux; `notify-rust` con `z` solo en
    Linux. En macOS y Windows ambas crates usan `default-features = false` sin
    features de Linux.
  - En `src/core/terminal.rs` la shell por defecto es `$SHELL` o `/bin/sh` en
    Unix y `%COMSPEC%` o `cmd.exe` en Windows; los tests de PTY y sus helpers
    quedan bajo `cfg(unix)`.
  - `src/main.rs` usa `windows_subsystem = "windows"` en builds release de
    Windows (en depuración conserva consola para logs).
  - `packaging/build-macos.sh` monta `OpenTemplates.app` y genera `.dmg` (o
    `.zip` si falta `hdiutil`); `packaging/build-windows.ps1` + plantilla NSIS
    `packaging/windows/installer.nsi` generan el instalador `.exe` (o `.zip`
    portable de respaldo si falta `makensis`).
- **Release automática y multiplataforma (P7 + pipeline portado de Tauri)**:
  - `.github/workflows/release-please.yml` corre al empujar a `main` con
    `.release-please-config.json` (tipo `rust`) y
    `.release-please-manifest.json`: mantiene un PR de release que sube la
    versión en `Cargo.toml`, sincroniza `Cargo.lock`, actualiza el manifiesto y
    escribe `CHANGELOG.md`. Al mergear ese PR en `main`, release-please crea el
    tag `vX.Y.Z` y un draft de release; nunca se publica antes de ese merge.
  - El tag `v*.*.*` dispara `.github/workflows/release.yml`, que usa una
    matriz Linux/macOS/Windows con `actions/upload-artifact@v4`. Linux ejecuta
    `packaging/build-deb.sh` y sube solo el `.deb`; macOS ejecuta
    `packaging/build-macos.sh` y sube solo el `.dmg`; Windows instala NSIS con
    Chocolatey y ejecuta `packaging/build-windows.ps1` para subir solo el
    instalador NSIS `.exe` (sin `.zip` portable como artefacto final).
  - Todos los runners rellenan la caché con `cargo fetch --locked` antes de los
    builds offline. Un job separado con `contents: write` descarga los
    artefactos, los adjunta al draft con `gh release upload` y publica la
    release con `gh release edit --draft=false`; el resto del workflow usa
    `contents: read`. No firma, no notariza y no toca `../OpenConfApp`.
  - `.github/workflows/sync-develop.yml` abre un PR `main -> develop` tras cada
    push a `main` para devolver los cambios de versión y `CHANGELOG.md`.
  - `.github/workflows/codeql.yml` analiza Rust y JavaScript/TypeScript
    (`security-extended`, `build-mode: none`) en push/PR a `main`/`develop` y
    semanalmente;
    `.github/workflows/security-audit.yml` ejecuta `cargo audit` cada semana;
    `.github/dependabot.yml` actualiza dependencias Cargo y acciones de GitHub.
- **Updater**: `core/updater.rs` consulta
  `https://api.github.com/repos/RoberPombo/OpenTemplates/releases/latest` al
  arrancar (silencioso si falla o no hay novedad) y desde el botón **Buscar
  actualizaciones** del diálogo «Acerca de». Si la release es más nueva y tiene
  asset para la plataforma/arquitectura (`.deb`, `.dmg` o `_setup.exe`), muestra
  un modal con las notas y **Actualizar ahora** descarga el asset a
  `temp/opentemplates-updates` y lo lanza con `xdg-open` (Linux), `open`
  (macOS) o ejecutando el `.exe` (Windows). No firma ni verifica el binario.
- **Pendiente**: firma/notarización, prueba de los artefactos en máquinas
  limpias (checklist en [`docs/verificacion-manual.md`](verificacion-manual.md)),
  ejecución real del workflow en GitHub Actions y prueba del updater contra una
  release publicada. En Linux el artefacto es `.deb`; **no se hace AppImage**.
- El diálogo «Acerca de» (`Acerca de OpenTemplates` en el encabezado de Ajustes
  y en la paleta con `Ctrl+K`) muestra la versión de la app y `AboutSlint`
  junto al texto de atribución, cubriendo la condición de la licencia Slint
  Royalty-free 2.0 (o GPL-3.0).

## Compilación offline verificada

Precondición: `PATH` incluye `~/.cargo/bin` y las dependencias del proyecto
están en la caché local de Cargo.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo test --offline
cargo build --offline
cargo build --release --offline
```

Resultado verificado el 2026-12-31:

- `cargo test --offline`: 992 tests de librería + 4 de binario en verde
  (3 ignorados en librería).
- `cargo build --offline`: OK.
- `cargo build --release --offline`: OK; binario
  `target/release/opentemplates-ui` (~19 MB).

En tiempo de ejecución la app sigue necesitando `opencode` en `PATH`,
`~/.opencode/bin` o `OPENCODE_BIN=/ruta/al/binario`, además de `git` (y `gh`
opcional para pull requests). En Linux el renderer `femtovg` necesita una
sesión gráfica con EGL/OpenGL y las bibliotecas del sistema que enlaza el
binario; calcúlalas en la máquina de build con:

```bash
ldd target/release/opentemplates-ui
```

## Linux

### Instalación manual (binario + `.desktop` + icono)

Con el binario release ya compilado:

```bash
install -Dm755 target/release/opentemplates-ui \
  ~/.local/bin/opentemplates-ui
```

El fichero `.desktop` está versionado en `packaging/opentemplates.desktop`
(validado con `desktop-file-validate`):

```ini
[Desktop Entry]
Type=Application
Version=1.0
Name=OpenTemplates
GenericName=Workspace Manager
Comment=Contextos de opencode compartidos por huella y perfiles por sesión
Exec=opentemplates-ui %U
Icon=opentemplates
Terminal=false
Categories=Development;Utility;
StartupNotify=true
StartupWMClass=OpenTemplates
```

Instalación manual del `.desktop`:

```bash
install -Dm644 packaging/opentemplates.desktop \
  ~/.local/share/applications/opentemplates.desktop
update-desktop-database ~/.local/share/applications 2>/dev/null || true
```

### Iconos

Los iconos están en `packaging/icons/` (copiados explícitamente de
`../OpenConfApp/src-tauri/icons`, sin tocar el proyecto original). Instalación
manual en el tema de iconos del usuario:

```bash
install -Dm644 packaging/icons/32x32.png \
  ~/.local/share/icons/hicolor/32x32/apps/opentemplates.png
install -Dm644 packaging/icons/128x128.png \
  ~/.local/share/icons/hicolor/128x128/apps/opentemplates.png
install -Dm644 packaging/icons/128x128@2x.png \
  ~/.local/share/icons/hicolor/256x256/apps/opentemplates.png
install -Dm644 packaging/icons/icon.png \
  ~/.local/share/icons/hicolor/512x512/apps/opentemplates.png
gtk-update-icon-cache ~/.local/share/icons/hicolor 2>/dev/null || true
```

El nombre del icono (`opentemplates.png`) coincide con la clave `Icon=` del
`.desktop`. Los ficheros `icon.ico` e `icon.icns` quedan disponibles en
`packaging/icons/` para los empaquetados de Windows y macOS.

### Paquete `.deb` (`packaging/build-deb.sh`)

El script `packaging/build-deb.sh` (P2) construye el `.deb` de forma
reproducible con herramientas del sistema (`cargo`, `dpkg-deb`, `ldd` y
`dpkg-query`), sin `cargo-deb` ni acceso a red:

```bash
packaging/build-deb.sh
```

El script añade `~/.cargo/bin` al `PATH`, lee la versión de `Cargo.toml`
(`0.3.0`), compila `cargo build --release --offline --locked`, prepara el árbol
en `target/dist/opentemplates_<version>_<arch>/` y escribe el paquete en
`target/dist/opentemplates_<version>_<arch>.deb` (ignorado por git porque todo
`target/` lo está). `DIST_DIR` permite cambiar el directorio de salida.

Contenido del paquete (verificado en local con `dpkg-deb --info` y
`dpkg-deb --contents`):

```text
opentemplates_0.3.0_amd64/
├── DEBIAN/control
└── usr/
    ├── bin/opentemplates-ui
    └── share/
        ├── applications/opentemplates.desktop
        ├── doc/opentemplates/copyright
        └── icons/hicolor/
            ├── 32x32/apps/opentemplates.png
            ├── 128x128/apps/opentemplates.png
            ├── 256x256/apps/opentemplates.png
            └── 512x512/apps/opentemplates.png
```

`DEBIAN/control` genera:

```text
Package: opentemplates
Version: 0.3.0
Architecture: amd64
Maintainer: Roberto Pombo Otero <robertopombootero@gmail.com>
Section: utils
Priority: optional
Homepage: https://github.com/RoberPombo/OpenTemplates
Depends: <dependencias calculadas>
Description: Contextos de opencode compartidos por huella y perfiles por sesión
 ...
```

Notas para el `.deb`:

- `Architecture` se toma de `dpkg --print-architecture` (el binario se compila
  nativo; no hay cross-compilación configurada).
- `Depends` se calcula con `ldd` + `dpkg-query -S` sobre las bibliotecas
  enlazadas (en local salen `libc6`, `libfontconfig1`, `libfreetype6`,
  `libexpat1`, `zlib1g`, `libbz2-1.0`, `libpng16-16t64`, `libbrotli1`,
  `libgcc-s1`) y se le añaden las que `winit`/`femtovg` cargan en tiempo de
  ejecución (`libegl1`, `libgl1`, `libwayland-client0`, `libwayland-egl1`,
  `libx11-6`, `libxkbcommon0`, `libxrandr2`, `libxi6`, `libxcursor1`,
  `libxinerama1`, `libxrender1`). Si no hay `ldd`/`dpkg-query`, usa una lista de
  respaldo.
- El copyright (`usr/share/doc/opentemplates/copyright`) sigue el formato
  máquina-legible de Debian con la licencia MIT completa de `LICENSE`.
- La app guarda datos en el directorio de datos del usuario bajo
  `com.alukard.opentemplates` y migra el legado de `com.alukard.openconf` al
  arrancar (`src/core/boot.rs`). El paquete no incluye ni sobrescribe datos de
  usuario y no tiene scripts de maintainer.
- `Depends` no incluye `xdg-desktop-portal` ni `zenity`: el diálogo nativo de
  `rfd` (P3/P4) los usa si están disponibles y, si no, la UI permite escribir
  la ruta absoluta en el campo manual. Si se quiere el diálogo nativo
  garantizado en un escritorio mínimo, instalarlo aparte.
- La instalación y el arranque del `.deb` en una máquina/VM limpia (Wayland y
  X11) están en el bloque 13 de
  [`docs/verificacion-manual.md`](verificacion-manual.md); la pasada manual
  completa sigue pendiente.
- El empaquetado con `cargo-deb` (metadatos `[package.metadata.deb]`) sería una
  alternativa, pero no está configurado ni verificado offline.

### CI (`.github/workflows/ci.yml`)

El workflow de CI se ejecuta en `pull_request` contra `main` y `develop`, en
`ubuntu-24.04`:

1. Instala Rust estable (con `clippy`) y cachea Cargo/`target` con
   `Swatinem/rust-cache`.
2. Instala `build-essential`, `pkg-config`, `libfontconfig1-dev` y
   `libfreetype6-dev`.
3. Ejecuta `cargo fetch --locked` para rellenar la caché en frío, después
   `cargo test --offline --locked`, `cargo clippy --all-targets --offline
   --locked -- -D warnings` y `cargo build --release --offline --locked`.
   No empaqueta `.deb` ni sube artefactos: eso queda para el workflow de
   release.

No publica releases, no firma binarios y no toca `../OpenConfApp`.

### Release automática y multiplataforma

El flujo replica el pipeline que había con Tauri:

1. Al mergear en `main`, `.github/workflows/release-please.yml` ejecuta
   release-please con `.release-please-config.json` y
   `.release-please-manifest.json` (tipo `rust`). Mientras haya cambios
   pendientes mantiene abierto un PR de release con la subida de versión en
   `Cargo.toml`, el `Cargo.lock` sincronizado, el manifiesto y `CHANGELOG.md`.
2. Al mergear ese PR de release en `main`, release-please crea el tag `vX.Y.Z`
   y un draft de GitHub Release. No se crea ninguna release al mergear features
   ni al empujar tags a mano.
3. El tag `v*.*.*` dispara `.github/workflows/release.yml`, que construye los
   tres artefactos en paralelo:

| Runner | Dependencias preparadas | Script | Artefactos mínimos |
| --- | --- | --- | --- |
| `ubuntu-24.04` | `build-essential`, `pkg-config`, `libfontconfig1-dev`, `libfreetype6-dev` | `packaging/build-deb.sh` | `target/dist/*.deb` |
| `macos-latest` | Rust estable (Xcode/CLT del runner) | `packaging/build-macos.sh` | `target/dist/*.dmg` (solo `.dmg`) |
| `windows-latest` | Rust estable y NSIS vía `choco install nsis` | `packaging/build-windows.ps1` | `target/dist/*_setup.exe` NSIS (solo `.exe`, sin `.zip`) |

Cada runner ejecuta `cargo fetch --locked` para llenar la caché de Cargo antes
de que los scripts compilen con `--offline --locked`, y sube sus ficheros con
`actions/upload-artifact@v4` usando nombres de artefacto por plataforma
(`opentemplates-linux-deb`, `opentemplates-macos`,
`opentemplates-windows`). Solo se suben los artefactos finales: `.deb` en
Linux, `.dmg` en macOS y `.exe` NSIS en Windows; los respaldos `.zip` de los
scripts para ejecuciones locales no se suben (`if-no-files-found: error` hace
fallar el job si falta el artefacto esperado).

El job `release` (con `needs: build`, `permissions: contents: write` y solo en
ese job; el resto usa `contents: read`) descarga todos los artefactos con
`actions/download-artifact@v4`, los adjunta al draft del tag con
`gh release upload --clobber` y publica la release con
`gh release edit --draft=false`. Las notas las genera release-please en
`CHANGELOG.md` y el draft.

`.github/workflows/sync-develop.yml` abre un PR `main -> develop` tras los
pushes a `main` para devolver la versión y el changelog a desarrollo. CodeQL
(`.github/workflows/codeql.yml`, Rust y JavaScript/TypeScript) y la auditoría semanal de Cargo
(`.github/workflows/security-audit.yml`, `cargo audit`) cubren la seguridad, y
`.github/dependabot.yml` mantiene actualizadas las dependencias Cargo y las
acciones.

El workflow no firma ni notariza binarios, no ejecuta updater y no toca
`../OpenConfApp`. Tampoco añade AppImage (decisión de la fase 4b). Queda
pendiente ejecutarlo en GitHub Actions y probar los artefactos resultantes en
máquinas limpias.

### Sin AppImage (decisión de la fase 4b)

En Linux el artefacto es solo el `.deb` de `packaging/build-deb.sh`; no se
añade AppDir ni `appimagetool` ni se publica AppImage.

## macOS (`packaging/build-macos.sh`)

El script `packaging/build-macos.sh` solo se ejecuta en macOS (el binario se
compila nativo con el backend `winit` de macOS). Añade `~/.cargo/bin` al
`PATH`, lee la versión de `Cargo.toml`, ejecuta
`cargo build --release --offline --locked` y monta:

```text
target/dist/OpenTemplates.app/
└── Contents/
    ├── Info.plist
    ├── MacOS/opentemplates-ui
    └── Resources/AppIcon.icns
```

`Info.plist` incluye `CFBundleName=OpenTemplates`,
`CFBundleIdentifier=com.alukard.opentemplates`,
`CFBundleVersion`/`CFBundleShortVersionString=<version>`,
`CFBundleExecutable=opentemplates-ui`, `CFBundleIconFile=AppIcon`,
`CFBundlePackageType=APPL` y `NSHighResolutionCapable=true`. El icono sale de
`packaging/icons/icon.icns`.

Después genera `target/dist/OpenTemplates_<version>_macos_<arch>.dmg` con
`hdiutil` (`UDZO`). Si `hdiutil` no está disponible, genera el respaldo
`target/dist/OpenTemplates_<version>_macos_<arch>.zip` con `zip`. `DIST_DIR`
permite cambiar el directorio de salida.

No verificado en esta máquina Linux: falta probar el script en macOS real.
No hay firma ni notarización; sin firma, Gatekeeper avisará al abrir el `.app`
o el `.dmg` descargado.

## Windows (`packaging/build-windows.ps1` + NSIS)

El script `packaging/build-windows.ps1` se ejecuta en Windows con PowerShell.
Añade `%USERPROFILE%\.cargo\bin` al `PATH`, lee la versión de `Cargo.toml`,
deduce la arquitectura de `PROCESSOR_ARCHITECTURE` (`AMD64`→`x64`,
`ARM64`→`arm64`) y ejecuta `cargo build --release --offline --locked`.

Prepara una carpeta portable interna en
`target/dist/OpenTemplates_<version>_windows_<arch>/` con
`opentemplates-ui.exe`, `LICENSE` y `packaging/windows/AVISO.txt`.

- Si `makensis` está instalado, compila la plantilla
  `packaging/windows/installer.nsi` con `packaging/icons/icon.ico` y genera el
  instalador principal `target/dist/OpenTemplates_<version>_windows_<arch>_setup.exe`
  (instalación por usuario en `%LOCALAPPDATA%\Programs\OpenTemplates`,
  accesos directos, desinstalador y claves de «Aplicaciones instaladas»).
- Si `makensis` no está disponible, genera como respaldo
  `target/dist/OpenTemplates_<version>_windows_<arch>.zip` con
  `Compress-Archive`.

`-DistDir` o `DIST_DIR` permiten cambiar el directorio de salida. El atributo
`windows_subsystem = "windows"` en release evita abrir consola.

No verificado en esta máquina Linux: falta probar la compilación, el
instalador NSIS y el desinstalador en Windows real, idealmente en una máquina
limpia. No hay firma de código Authenticode.

## Requisitos de metadatos antes de publicar

1. ~~Iconos propios (PNG 32/128/256, `.ico`, `.icns`) en el repo.~~ Hecho en
   P1: `packaging/icons/`.
2. ~~`LICENSE` MIT en la raíz del repo de Slint.~~ Hecho en P1.
3. ~~Fichero `.desktop` versionado en el repo.~~ Hecho en P1:
   `packaging/opentemplates.desktop`.
4. ~~Dependencias de sistema del `.deb` calculadas desde `ldd`.~~ Hecho en P2:
   `packaging/build-deb.sh` las deriva con `ldd` + `dpkg-query` y añade las de
   EGL/OpenGL/X11/Wayland cargadas en runtime.
5. Workflow de CI que ejecuta tests/clippy/build offline: ~~hecho en P2~~
   (`.github/workflows/ci.yml`). Release automática con release-please al
   mergear en `main` (`.github/workflows/release-please.yml`) y workflow
   multiplataforma que genera `.deb`/`.dmg`/`.exe`, los adjunta al draft y lo
   publica en tags `v*.*.*` (`.github/workflows/release.yml`): ~~hecho en
   P7~~. El updater está implementado en `core/updater.rs` sin Tauri
   (comprobación de `releases/latest`, descarga y lanzamiento del instalador
   de la plataforma).
6. ~~Checklist de verificación manual con GUI y `.deb` instalado.~~ Documentada
   en P5 en [`docs/verificacion-manual.md`](verificacion-manual.md); **su
   ejecución real sigue pendiente**.
7. Prueba en una máquina/VM limpia de Linux (X11 y Wayland), macOS y Windows.
   Los scripts de empaquetado `.deb`, `.dmg`/`.zip` y `.exe` NSIS/`.zip` y el
   workflow de release existen (P6/P7), pero solo el `.deb` está verificado en
   Linux; los de macOS y Windows, la firma/notarización y las pruebas en
   máquinas limpias siguen pendientes. AppImage queda descartado por decisión
   de la fase 4b.

Los puntos 5 (decisión sobre updater), 6 (ejecutar la checklist manual) y 7
(firma/notarización y verificación de artefactos macOS/Windows y máquinas
limpias) siguen pendientes; `../OpenConfApp` permanece intacto.
