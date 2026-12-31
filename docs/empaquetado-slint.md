# Empaquetado de la UI Slint

Este documento describe cómo compilar y empaquetar la app Rust + Slint
(`opentemplates-ui`, versión `0.2.4`) por plataforma con lo que existe hoy en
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
  - `.github/workflows/ci.yml` ejecuta tests y build release offline en Ubuntu
    y sube el `.deb` como artefacto (sin publicar releases).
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
- **Pendiente**: AppDir de AppImage, `Info.plist`/bundle de macOS, instalador
  de Windows, workflow de release/updater y pruebas del `.deb` en máquinas
  limpias (checklist en [`docs/verificacion-manual.md`](verificacion-manual.md)).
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
(`0.2.4`), compila `cargo build --release --offline --locked`, prepara el árbol
en `target/dist/opentemplates_<version>_<arch>/` y escribe el paquete en
`target/dist/opentemplates_<version>_<arch>.deb` (ignorado por git porque todo
`target/` lo está). `DIST_DIR` permite cambiar el directorio de salida.

Contenido del paquete (verificado en local con `dpkg-deb --info` y
`dpkg-deb --contents`):

```text
opentemplates_0.2.4_amd64/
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
Version: 0.2.4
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

El workflow de CI (P2) se ejecuta en `ubuntu-latest` para `push` a `main` y
`pull_request`:

1. Instala Rust estable y cachea Cargo/`target` con `Swatinem/rust-cache@v2`.
2. Instala `pkg-config`, `libfontconfig1-dev` y `libfreetype6-dev`.
3. Ejecuta `cargo fetch --locked` para rellenar la caché en frío y después
   `cargo test --offline --locked` y `cargo build --release --offline --locked`.
4. Ejecuta `packaging/build-deb.sh` y sube `target/dist/*.deb` como artefacto
   `opentemplates-linux-deb` con `actions/upload-artifact@v4`.

No publica releases, no firma binarios y no toca `../OpenConfApp`.

### AppImage (pendiente, no verificable aquí)

No hay AppDir ni `appimagetool` en el repo ni en esta máquina, así que queda
pendiente de verificar. El AppDir mínimo sería:

```text
OpenTemplates.AppDir/
├── AppRun                  # exec usr/bin/opentemplates-ui
├── opentemplates.desktop   # copia del .desktop
├── opentemplates.png       # icono 256×256
└── usr/bin/opentemplates-ui
```

Empaquetado con `appimagetool OpenTemplates.AppDir OpenTemplates-0.2.4-x86_64.AppImage`
(herramienta externa, no verificada en esta sesión). Antes de publicar hay que
probar el AppImage en un entorno limpio y comprobar que encuentra las
bibliotecas del sistema y el binario `opencode`.

## macOS (pendiente, no verificable aquí)

Solo se puede compilar en macOS (backend `winit` nativo), que no está
disponible en esta máquina. No hay bundle configurado; el `.app` mínimo sería:

```text
OpenTemplates.app/
└── Contents/
    ├── Info.plist
    ├── MacOS/opentemplates-ui
    └── Resources/AppIcon.icns
```

`Info.plist` debe incluir al menos `CFBundleName=OpenTemplates`,
`CFBundleIdentifier=com.alukard.opentemplates`,
`CFBundleShortVersionString=0.2.4`, `CFBundleExecutable=opentemplates-ui`,
`CFBundleIconFile=AppIcon` y `NSHighResolutionCapable=true`. El icono
`packaging/icons/icon.icns` ya está en el repo, pero faltan la configuración
del bundle y de firma/notarización; sin firma, Gatekeeper
avisará al abrir el `.app` descargado.

## Windows (pendiente, no verificable aquí)

En Windows (no disponible en esta máquina), `cargo build --release --offline` produce
`target\release\opentemplates-ui.exe`. El icono
`packaging/icons/icon.ico` ya está en el repo, pero no hay instalador
NSIS/WiX. Para empaquetarlo como app de escritorio hará falta:

- usar ese `.ico` y, si se quiere ocultar la consola, compilar con el
  atributo de subsistema GUI de Windows (`windows_subsystem = "windows"` en
  release) o empaquetar con un lanzador que lo oculte;
- un instalador (NSIS o WiX) con metadatos de fabricante, versión e
  identificador `com.alukard.opentemplates`.

No hay build ni verificación de Windows en esta sesión.

## Requisitos de metadatos antes de publicar

1. ~~Iconos propios (PNG 32/128/256, `.ico`, `.icns`) en el repo.~~ Hecho en
   P1: `packaging/icons/`.
2. ~~`LICENSE` MIT en la raíz del repo de Slint.~~ Hecho en P1.
3. ~~Fichero `.desktop` versionado en el repo.~~ Hecho en P1:
   `packaging/opentemplates.desktop`.
4. ~~Dependencias de sistema del `.deb` calculadas desde `ldd`.~~ Hecho en P2:
   `packaging/build-deb.sh` las deriva con `ldd` + `dpkg-query` y añade las de
   EGL/OpenGL/X11/Wayland cargadas en runtime.
5. Workflow de CI que ejecuta tests/build offline y genera el `.deb` como
   artefacto: ~~hecho en P2~~ (`.github/workflows/ci.yml`). Queda pendiente el
   workflow de release/publicación y la decisión sobre updater (el actual de
   `../OpenConfApp` usa Tauri y no aplica a este binario).
6. ~~Checklist de verificación manual con GUI y `.deb` instalado.~~ Documentada
   en P5 en [`docs/verificacion-manual.md`](verificacion-manual.md); **su
   ejecución real sigue pendiente**.
7. Prueba en una máquina/VM limpia de Linux (X11 y Wayland), macOS y Windows;
   también quedan pendientes AppImage, bundle macOS e instalador Windows.

Los puntos 5 (release/updater), 6 (ejecutar la checklist manual) y 7
(artefactos por plataforma y máquinas limpias) siguen pendientes;
`../OpenConfApp` permanece intacto.
