#!/usr/bin/env bash
set -euo pipefail

# Requires: cargo-apk (`cargo install cargo-apk`), Android SDK & NDK (`ANDROID_NDK_HOME` set)
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

rustup target add aarch64-linux-android armv7-linux-androideabi
cargo apk build --release
echo "APK generado dentro de target/release/apk/"
