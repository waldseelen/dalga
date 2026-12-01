#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"

mkdir -p "$BIN_DIR" "$APP_DIR"
ln -sf "${ROOT_DIR}/target/release/dalga" "${BIN_DIR}/dalga"
ln -sf "${ROOT_DIR}/target/release/dalga-cli" "${BIN_DIR}/dalga-cli"

cat > "${APP_DIR}/dalga.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Dalga
Comment=Native YouTube Music and media desktop player
Exec=${BIN_DIR}/dalga
Icon=dalga
Terminal=false
Categories=AudioVideo;Audio;Player;
StartupWMClass=dalga
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

echo "Installed: ${BIN_DIR}/dalga, ${BIN_DIR}/dalga-cli, ${APP_DIR}/dalga.desktop"