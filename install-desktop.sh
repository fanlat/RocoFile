#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_PATH="$SCRIPT_DIR/target/release/rocofile"
LOCAL_BIN_DIR="$HOME/.local/bin"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"

if [ ! -f "$BIN_PATH" ]; then
    echo "Compilando Rocofile en modo release..."
    (cd "$SCRIPT_DIR" && cargo build --release)
fi

mkdir -p "$LOCAL_BIN_DIR" "$ICON_DIR/512x512/apps" "$ICON_DIR/256x256/apps" "$APP_DIR"
if [ ! "$BIN_PATH" -ef "$LOCAL_BIN_DIR/rocofile" ]; then
    cp "$BIN_PATH" "$LOCAL_BIN_DIR/rocofile"
    chmod +x "$LOCAL_BIN_DIR/rocofile"
fi

cp "$SCRIPT_DIR/assets/icon-512.png" "$ICON_DIR/512x512/apps/rocofile.png"
cp "$SCRIPT_DIR/assets/icon.png" "$ICON_DIR/256x256/apps/rocofile.png"

sed "s|^Exec=.*|Exec=$LOCAL_BIN_DIR/rocofile|" "$SCRIPT_DIR/assets/rocofile.desktop" > "$APP_DIR/rocofile.desktop"

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$ICON_DIR" 2>/dev/null || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" 2>/dev/null || true
fi

echo "Binario, icono y lanzador de Rocofile instalados en:"
echo "  - $LOCAL_BIN_DIR/rocofile"
echo "  - $ICON_DIR/256x256/apps/rocofile.png"
echo "  - $ICON_DIR/512x512/apps/rocofile.png"
echo "  - $APP_DIR/rocofile.desktop"
