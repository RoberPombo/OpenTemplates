#!/usr/bin/env bash
# Construye OpenTemplates.app y un .dmg (o .zip si no hay hdiutil) de forma
# reproducible y offline. Solo se ejecuta en macOS.
# Uso: packaging/build-macos.sh
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "packaging/build-macos.sh solo se puede ejecutar en macOS" >&2
  exit 1
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export PATH="$HOME/.cargo/bin:$PATH"

VERSION="$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"
if [[ -z "$VERSION" ]]; then
  echo "No se pudo leer la versión de Cargo.toml" >&2
  exit 1
fi

ARCH="$(uname -m)"
DIST_DIR="${DIST_DIR:-$ROOT/target/dist}"
APP_NAME="OpenTemplates"
APP_DIR="$DIST_DIR/$APP_NAME.app"
DMG_PATH="$DIST_DIR/${APP_NAME}_${VERSION}_macos_${ARCH}.dmg"
ZIP_PATH="$DIST_DIR/${APP_NAME}_${VERSION}_macos_${ARCH}.zip"
BIN="$ROOT/target/release/opentemplates-ui"

echo "Compilando release offline ($VERSION, macOS $ARCH)..."
cargo build --release --offline --locked

if [[ ! -x "$BIN" ]]; then
  echo "No se encontró el binario release: $BIN" >&2
  exit 1
fi

rm -rf "$APP_DIR" "$DMG_PATH" "$ZIP_PATH"
install -d -m755 "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

install -m755 "$BIN" "$APP_DIR/Contents/MacOS/opentemplates-ui"
install -m644 packaging/icons/icon.icns "$APP_DIR/Contents/Resources/AppIcon.icns"

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>OpenTemplates</string>
  <key>CFBundleDisplayName</key>
  <string>OpenTemplates</string>
  <key>CFBundleIdentifier</key>
  <string>com.alukard.opentemplates</string>
  <key>CFBundleVersion</key>
  <string>$VERSION</string>
  <key>CFBundleShortVersionString</key>
  <string>$VERSION</string>
  <key>CFBundleExecutable</key>
  <string>opentemplates-ui</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF
chmod 644 "$APP_DIR/Contents/Info.plist"

if command -v hdiutil >/dev/null 2>&1; then
  hdiutil create \
    -volname "OpenTemplates $VERSION" \
    -srcfolder "$APP_DIR" \
    -ov -format UDZO \
    "$DMG_PATH" >/dev/null
  echo "Paquete generado: $DMG_PATH"
else
  (cd "$DIST_DIR" && zip -qry "$ZIP_PATH" "$APP_NAME.app")
  echo "hdiutil no está disponible; paquete ZIP generado: $ZIP_PATH"
fi
