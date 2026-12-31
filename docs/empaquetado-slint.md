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
- **No hay todavía** iconos, fichero `.desktop`, configuración de `.deb`,
  AppDir de AppImage, `Info.plist`, instalador de Windows, `LICENSE` en la raíz
  de este repo ni workflow de release/updater. El proyecto hermano
  `../OpenConfApp` tiene iconos y configuración Tauri, pero **no se copian ni se
  tocan** en esta tarea: los recursos de empaquetado de Slint deben añadirse
  aquí de forma deliberada en una tarea posterior.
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

- `cargo test --offline`: 980 tests de librería + 3 de binario en verde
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

El fichero `.desktop` **no existe aún en el repo**; cuando se añada (por
ejemplo como `packaging/opentemplates.desktop`), debe tener esta forma mínima:

```ini
[Desktop Entry]
Type=Application
Name=OpenTemplates
Comment=Contextos de opencode compartidos por huella y perfiles por sesión
Exec=opentemplates-ui %U
Icon=opentemplates
Terminal=false
Categories=Development;Utility;
StartupWMClass=OpenTemplates
```

Instalación manual del `.desktop`:

```bash
install -Dm644 packaging/opentemplates.desktop \
  ~/.local/share/applications/opentemplates.desktop
update-desktop-database ~/.local/share/applications 2>/dev/null || true
```

### Iconos (requisito pendiente)

No hay iconos propios en este repo. Para integrar la app en el escritorio hacen
falta, como mínimo, PNG de 32×32, 128×128 y 256×256 (opcionalmente SVG
escalable) en `~/.local/share/icons/hicolor/<tamaño>/apps/opentemplates.png` o
`/usr/share/icons/hicolor/...`. El nombre del icono debe coincidir con la clave
`Icon=` del `.desktop`. Si se reutilizan iconos existentes de `../OpenConfApp`
habrá que decidirlo y copiarlos explícitamente en el repo de Slint, nunca
modificando el proyecto original.

### Paquete `.deb` (sin configurar en el repo)

No hay configuración de `cargo-deb` ni script de `dpkg-deb` en el repositorio.
El empaquetado mínimo con herramientas del sistema sería:

```text
opentemplates_0.2.4_amd64/
├── DEBIAN/control
└── usr/
    ├── bin/opentemplates-ui
    └── share/
        ├── applications/opentemplates.desktop
        ├── doc/opentemplates/copyright
        └── icons/hicolor/.../apps/opentemplates.png
```

`DEBIAN/control` mínimo:

```text
Package: opentemplates
Version: 0.2.4
Architecture: amd64
Maintainer: <responsable del paquete>
Section: utils
Priority: optional
Homepage: https://github.com/RoberPombo/OpenTemplates
Description: Contextos de opencode compartidos por huella y perfiles por sesión
Depends: <dependencias obtenidas con ldd, p. ej. libc6, libegl1, libgl1, ...>
```

Construcción:

```bash
dpkg-deb --build --root-owner-group opentemplates_0.2.4_amd64 \
  opentemplates_0.2.4_amd64.deb
```

Notas para el `.deb`:

- `Architecture` debe corresponder a la máquina de build (el binario actual se
  compila nativo; no hay cross-compilación configurada).
- Las dependencias reales deben salir de `ldd` y de los requisitos de runtime
  (EGL/OpenGL, X11/Wayland, fontconfig, etc.), no inventarse.
- La app guarda datos en el directorio de datos del usuario bajo
  `com.alukard.opentemplates` y migra el legado de `com.alukard.openconf` al
  arrancar (`src/core/boot.rs`). El paquete no debe incluir ni sobrescribir
  datos de usuario; los scripts de maintainer no deben borrar esos directorios.
- El empaquetado con `cargo-deb` (metadatos `[package.metadata.deb]`) sería una
  alternativa, pero hoy no está configurado ni verificado offline.

### AppImage (sin configurar en el repo)

No hay AppDir ni `appimagetool` en el repo. El AppDir mínimo sería:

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

## macOS

Solo se puede compilar en macOS (backend `winit` nativo). No hay bundle
configurado; el `.app` mínimo sería:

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
`CFBundleIconFile=AppIcon` y `NSHighResolutionCapable=true`. Faltan el
`.icns` y la configuración de firma/notarización; sin firma, Gatekeeper
avisará al abrir el `.app` descargado.

## Windows

En Windows, `cargo build --release --offline` produce
`target\release\opentemplates-ui.exe`. No hay instalador NSIS/WiX ni icono
`.ico` en este repo. Para empaquetarlo como app de escritorio hará falta:

- un `.ico` propio y, si se quiere ocultar la consola, compilar con el
  atributo de subsistema GUI de Windows (`windows_subsystem = "windows"` en
  release) o empaquetar con un lanzador que lo oculte;
- un instalador (NSIS o WiX) con metadatos de fabricante, versión e
  identificador `com.alukard.opentemplates`.

No hay build ni verificación de Windows en esta sesión.

## Requisitos de metadatos antes de publicar

1. Iconos propios (PNG 32/128/256, `.ico`, `.icns`) en el repo.
2. `LICENSE` MIT en la raíz del repo de Slint (la app original es MIT; el
   diálogo «Acerca de» ya declara la licencia).
3. Fichero `.desktop` versionado en el repo.
4. Dependencias de sistema del `.deb` calculadas desde `ldd`.
5. Workflow de release/CI y decisión sobre updater (el actual de
   `../OpenConfApp` usa Tauri y no aplica a este binario).
6. Prueba en una máquina/VM limpia de Linux (X11 y Wayland), macOS y Windows.

Todo lo anterior queda pendiente y no se ha ejecutado en W10; `../OpenConfApp`
permanece intacto.
