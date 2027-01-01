#!/usr/bin/env bash
# Builds the plugin and starts a local Pumpkin test server.
# Usage: ./run-server.sh
# Optional variables: PUMPKIN_PORT (default 25566), ONLINE_MODE (default true).
# While the server is running, ./scripts/build-plugin.sh rebuilds and copies the
# plugin; Pumpkin hot-reloads it thanks to hot_reload = true.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SERVER_DIR="$ROOT/.pumpkin"
PUMPKIN_VERSION="0.3.0+26.4-26.70"
PUMPKIN_PORT="${PUMPKIN_PORT:-25566}"
ONLINE_MODE="${ONLINE_MODE:-true}"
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
            echo "Platform not supported by this script: $os $arch" >&2
            echo "Download Pumpkin manually from https://pumpkinmc.org/download/" >&2
            exit 1
            ;;
    esac
}

mkdir -p "$SERVER_DIR/plugins"

if [[ ! -x "$PUMPKIN_BIN" ]]; then
    ASSET="$(detect_asset)"
    URL="https://github.com/Pumpkin-MC/Pumpkin/releases/download/${PUMPKIN_VERSION//+/%2B}/$ASSET"
    echo "Downloading Pumpkin $PUMPKIN_VERSION ($ASSET)..."
    curl -fL "$URL" -o "$PUMPKIN_BIN.tmp"
    chmod +x "$PUMPKIN_BIN.tmp"
    mv "$PUMPKIN_BIN.tmp" "$PUMPKIN_BIN"
fi

# Create the default pumpkin.toml if it does not exist.
if [[ ! -f "$SERVER_DIR/pumpkin.toml" ]]; then
    (cd "$SERVER_DIR" && "$PUMPKIN_BIN" --init-settings >/dev/null 2>&1 || true)
fi

# Local development settings: hot reload, Java online mode (overridable via
# ONLINE_MODE), a dedicated port (to avoid clashing with another server on
# 25565), Bedrock disabled and the plugin's data-folder permissions pre-approved.
python3 - "$SERVER_DIR/pumpkin.toml" "$PUMPKIN_PORT" "$ONLINE_MODE" <<'PY'
import re
import sys

path, port, online_mode = sys.argv[1], sys.argv[2], sys.argv[3]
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
text = set_key(text, "networking.java", "online_mode", online_mode)
text = set_key(text, "networking.java", "address", f'"0.0.0.0:{port}"')
text = set_key(text, "networking.bedrock", "enabled", "false")

# Pre-approve the plugin's own data-folder permissions for local testing.
override_section = "plugins.overrides.thetowers"
permissions = '["fs.read.data", "fs.write.data"]'
if f"[{override_section}]" not in text:
    text = text.rstrip("\n") + f"\n\n[{override_section}]\nallowed_permissions = {permissions}\n"
else:
    text = set_key(text, override_section, "allowed_permissions", permissions)

with open(path, "w", encoding="utf-8") as f:
    f.write(text)
PY

"$ROOT/scripts/build-plugin.sh"

echo "Starting Pumpkin in $SERVER_DIR (Ctrl+C to stop)..."
echo "Connect to localhost:$PUMPKIN_PORT"
cd "$SERVER_DIR"
exec "$PUMPKIN_BIN"
