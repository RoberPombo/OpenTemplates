#!/usr/bin/env bash
# Construye un paquete .deb de opentemplates-ui de forma reproducible y offline.
# Uso: packaging/build-deb.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export PATH="$HOME/.cargo/bin:$PATH"

VERSION="$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"
if [[ -z "$VERSION" ]]; then
  echo "No se pudo leer la versión de Cargo.toml" >&2
  exit 1
fi

ARCH="$(dpkg --print-architecture)"
DIST_DIR="${DIST_DIR:-$ROOT/target/dist}"
PKG_NAME="opentemplates_${VERSION}_${ARCH}"
PKG_DIR="$DIST_DIR/$PKG_NAME"
DEB_PATH="$DIST_DIR/${PKG_NAME}.deb"
BIN="$ROOT/target/release/opentemplates-ui"

echo "Compilando release offline ($VERSION, $ARCH)..."
cargo build --release --offline --locked

if [[ ! -x "$BIN" ]]; then
  echo "No se encontró el binario release: $BIN" >&2
  exit 1
fi

rm -rf "$PKG_DIR" "$DEB_PATH"
install -d -m755 "$PKG_DIR/DEBIAN" \
  "$PKG_DIR/usr/bin" \
  "$PKG_DIR/usr/share/applications" \
  "$PKG_DIR/usr/share/doc/opentemplates" \
  "$PKG_DIR/usr/share/icons/hicolor/32x32/apps" \
  "$PKG_DIR/usr/share/icons/hicolor/128x128/apps" \
  "$PKG_DIR/usr/share/icons/hicolor/256x256/apps" \
  "$PKG_DIR/usr/share/icons/hicolor/512x512/apps"

install -m755 "$BIN" "$PKG_DIR/usr/bin/opentemplates-ui"
install -m644 packaging/opentemplates.desktop \
  "$PKG_DIR/usr/share/applications/opentemplates.desktop"
install -m644 packaging/icons/32x32.png \
  "$PKG_DIR/usr/share/icons/hicolor/32x32/apps/opentemplates.png"
install -m644 packaging/icons/128x128.png \
  "$PKG_DIR/usr/share/icons/hicolor/128x128/apps/opentemplates.png"
install -m644 packaging/icons/128x128@2x.png \
  "$PKG_DIR/usr/share/icons/hicolor/256x256/apps/opentemplates.png"
install -m644 packaging/icons/icon.png \
  "$PKG_DIR/usr/share/icons/hicolor/512x512/apps/opentemplates.png"

{
  cat <<'EOF'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: OpenTemplates
Upstream-Contact: Roberto Pombo Otero
Source: https://github.com/RoberPombo/OpenTemplates

Files: *
Copyright: 2026 Roberto Pombo Otero
License: MIT

EOF
  sed 's/^$/./; s/^/ /' LICENSE
} > "$PKG_DIR/usr/share/doc/opentemplates/copyright"
chmod 644 "$PKG_DIR/usr/share/doc/opentemplates/copyright"

# Dependencias enlazadas: se resuelven a paquetes Debian con ldd + dpkg-query.
# Se añaden bibliotecas que winit/femtovg cargan en tiempo de ejecución (EGL/GL,
# X11/Wayland) y que por tanto no aparecen en ldd.
declare -a DEPS=()
if command -v ldd >/dev/null 2>&1 && command -v dpkg-query >/dev/null 2>&1; then
  mapfile -t LIBS < <(
    ldd "$BIN" 2>/dev/null |
      awk '/=> \// { print $3 } /^[[:space:]]*\// { print $1 }'
  )
  for lib in "${LIBS[@]}"; do
    [[ -e "$lib" ]] || continue
    # Con `pipefail`, un `dpkg-query` que no resuelve una ruta (p. ej. el
    # enlazador dinámico) abortaría el script; se ignora y se sigue con ldd.
    pkg="$(
      LC_ALL=C dpkg-query -S "$lib" 2>/dev/null |
        awk -F': ' '{ name=$1; sub(/:.*/, "", name); if (name ~ /^[a-z0-9][a-z0-9+.-]*$/) { print name; exit } }' || true
    )"
    [[ -n "$pkg" ]] && DEPS+=("$pkg")
  done
fi

if [[ ${#DEPS[@]} -eq 0 ]]; then
  # Respaldo si no hay ldd/dpkg-query disponibles en la máquina de build.
  DEPS=(libc6 libfontconfig1 libfreetype6 libexpat1 zlib1g libbz2-1.0 libpng16-16t64 libbrotli1 libgcc-s1)
fi

DEPS+=(libegl1 libgl1 libwayland-client0 libwayland-egl1 libx11-6 libxkbcommon0 libxrandr2 libxi6 libxcursor1 libxinerama1 libxrender1)

DEPENDS="$(printf '%s\n' "${DEPS[@]}" | sort -u |
  awk 'BEGIN { ORS=""; sep="" } { print sep $0; sep=", " }')"

cat > "$PKG_DIR/DEBIAN/control" <<EOF
Package: opentemplates
Version: $VERSION
Architecture: $ARCH
Maintainer: Roberto Pombo Otero <robertopombootero@gmail.com>
Section: utils
Priority: optional
Homepage: https://github.com/RoberPombo/OpenTemplates
Depends: $DEPENDS
Description: Contextos de opencode compartidos por huella y perfiles por sesión
 OpenTemplates gestiona workspaces y perfiles de opencode en una interfaz
 de escritorio nativa construida con Rust y Slint.
EOF
chmod 644 "$PKG_DIR/DEBIAN/control"

chmod 755 "$PKG_DIR"

dpkg-deb --build --root-owner-group "$PKG_DIR" "$DEB_PATH" >/dev/null
echo "Paquete generado: $DEB_PATH"
