#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN_SRC="$ROOT_DIR/target/release/diskpulse"

if [[ ! -x "$BIN_SRC" ]]; then
  echo "Compilando DiskPulse en modo release..."
  (cd "$ROOT_DIR" && cargo build --release)
fi

mkdir -p "$HOME/.local/bin"
mkdir -p "$HOME/.local/share/applications"
mkdir -p "$HOME/.local/share/icons/hicolor/256x256/apps"

cp "$BIN_SRC" "$HOME/.local/bin/diskpulse"
chmod +x "$HOME/.local/bin/diskpulse"
cp "$ROOT_DIR/assets/icon.png" "$HOME/.local/share/icons/hicolor/256x256/apps/diskpulse.png"
cp "$ROOT_DIR/packaging/linux/diskpulse.desktop" "$HOME/.local/share/applications/diskpulse.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi

echo "DiskPulse instalado en ~/.local/bin/diskpulse y agregado al menú de aplicaciones."
