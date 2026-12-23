#!/usr/bin/env bash
# Compila el plugin en modo release y lo copia al servidor local de pruebas.
# Con el servidor en marcha (hot_reload = true), Pumpkin recarga el plugin solo.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SERVER_DIR="$ROOT/.pumpkin"
BUILD_DIR="$ROOT/target/wasm32-wasip3/release"

cd "$ROOT"
cargo build --release

mkdir -p "$SERVER_DIR/plugins"
cp "$BUILD_DIR/prueba.wasm" "$SERVER_DIR/plugins/prueba.wasm"

echo "Plugin copiado a $SERVER_DIR/plugins/prueba.wasm"
