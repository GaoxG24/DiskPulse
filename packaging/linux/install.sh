#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ -x "$SCRIPT_DIR/diskpulse" ]]; then
  BIN_SRC="$SCRIPT_DIR/diskpulse"
  ICON_SRC="$SCRIPT_DIR/icon.png"
  DESKTOP_SRC="$SCRIPT_DIR/diskpulse.desktop"
else
  ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
  BIN_SRC="$ROOT_DIR/target/release/diskpulse"
  ICON_SRC="$ROOT_DIR/assets/icon.png"
  DESKTOP_SRC="$ROOT_DIR/packaging/linux/diskpulse.desktop"
  if [[ ! -x "$BIN_SRC" ]]; then
    echo "Compilando DiskPulse en modo release..."
    (cd "$ROOT_DIR" && cargo build --release)
  fi
fi

mkdir -p "$HOME/.local/bin"
mkdir -p "$HOME/.local/share/applications"
mkdir -p "$HOME/.local/share/icons/hicolor/256x256/apps"

cp -f "$BIN_SRC" "$HOME/.local/bin/diskpulse.tmp"
chmod +x "$HOME/.local/bin/diskpulse.tmp"
mv -f "$HOME/.local/bin/diskpulse.tmp" "$HOME/.local/bin/diskpulse"
cp "$ICON_SRC" "$HOME/.local/share/icons/hicolor/256x256/apps/diskpulse.png"
cp "$DESKTOP_SRC" "$HOME/.local/share/applications/diskpulse.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi

echo "DiskPulse instalado en ~/.local/bin/diskpulse y agregado al menú de aplicaciones."
