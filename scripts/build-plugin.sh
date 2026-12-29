#!/usr/bin/env bash
# Builds the plugin in release mode and copies it to the local test server.
# While the server is running (hot_reload = true), Pumpkin reloads the plugin automatically.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SERVER_DIR="$ROOT/.pumpkin"
BUILD_DIR="$ROOT/target/wasm32-wasip3/release"

cd "$ROOT"
cargo build --release

mkdir -p "$SERVER_DIR/plugins"
cp "$BUILD_DIR/thetowers.wasm" "$SERVER_DIR/plugins/thetowers.wasm"

echo "Plugin copied to $SERVER_DIR/plugins/thetowers.wasm"
