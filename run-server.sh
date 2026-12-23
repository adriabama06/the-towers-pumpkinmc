#!/usr/bin/env bash
# Compila el plugin y arranca un servidor Pumpkin local de pruebas.
# Uso: ./run-server.sh
# Variables opcionales: PUMPKIN_PORT (por defecto 25566).
# Con el servidor arrancado, ./scripts/build-plugin.sh recompila y copia el
# plugin; Pumpkin lo recarga en caliente gracias a hot_reload = true.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SERVER_DIR="$ROOT/.pumpkin"
PUMPKIN_VERSION="0.3.0+26.4-26.70"
PUMPKIN_PORT="${PUMPKIN_PORT:-25566}"
PUMPKIN_BIN="$SERVER_DIR/pumpkin"

detect_asset() {
    local os arch
    os="$(uname -s)"
    arch="$(uname -m)"

    case "$os-$arch" in
        Linux-x86_64|Linux-amd64) echo "pumpkin-X64-Linux" ;;
        Linux-aarch64|Linux-arm64) echo "pumpkin-ARM64-Linux" ;;
        Darwin-arm64) echo "pumpkin-ARM64-macOS" ;;
        *)
            echo "Plataforma no soportada por este script: $os $arch" >&2
            echo "Descarga Pumpkin manualmente desde https://pumpkinmc.org/download/" >&2
            exit 1
            ;;
    esac
}

mkdir -p "$SERVER_DIR/plugins"

if [[ ! -x "$PUMPKIN_BIN" ]]; then
    ASSET="$(detect_asset)"
    URL="https://github.com/Pumpkin-MC/Pumpkin/releases/download/${PUMPKIN_VERSION//+/%2B}/$ASSET"
    echo "Descargando Pumpkin $PUMPKIN_VERSION ($ASSET)..."
    curl -fL "$URL" -o "$PUMPKIN_BIN.tmp"
    chmod +x "$PUMPKIN_BIN.tmp"
    mv "$PUMPKIN_BIN.tmp" "$PUMPKIN_BIN"
fi

# Crea pumpkin.toml por defecto si no existe.
if [[ ! -f "$SERVER_DIR/pumpkin.toml" ]]; then
    (cd "$SERVER_DIR" && "$PUMPKIN_BIN" --init-settings >/dev/null 2>&1 || true)
fi

# Ajustes para desarrollo local: recarga en caliente, modo offline, puerto
# propio (para no chocar con otro servidor en 25565) y Bedrock desactivado.
python3 - "$SERVER_DIR/pumpkin.toml" "$PUMPKIN_PORT" <<'PY'
import re
import sys

path, port = sys.argv[1], sys.argv[2]
with open(path, "r", encoding="utf-8") as f:
    text = f.read()


def set_key(text, section, key, value):
    section_re = re.compile(
        rf"(^\[{re.escape(section)}\]\r?\n)(.*?)(?=^\[|\Z)", re.M | re.S
    )
    match = section_re.search(text)
    if match is None:
        return text.rstrip("\n") + f"\n\n[{section}]\n{key} = {value}\n"
    body = match.group(2)
    line_re = re.compile(rf"^{re.escape(key)}\s*=.*$", re.M)
    if line_re.search(body):
        body = line_re.sub(f"{key} = {value}", body, count=1)
    else:
        body = body.rstrip("\n") + f"\n{key} = {value}\n"
    return text[: match.start()] + match.group(1) + body + text[match.end() :]


text = set_key(text, "plugins", "hot_reload", "true")
text = set_key(text, "networking.java", "online_mode", "false")
text = set_key(text, "networking.java", "address", f'"127.0.0.1:{port}"')
text = set_key(text, "networking.bedrock", "enabled", "false")

with open(path, "w", encoding="utf-8") as f:
    f.write(text)
PY

"$ROOT/scripts/build-plugin.sh"

echo "Arrancando Pumpkin en $SERVER_DIR (Ctrl+C para parar)..."
echo "Conéctate a localhost:$PUMPKIN_PORT"
cd "$SERVER_DIR"
exec "$PUMPKIN_BIN"
