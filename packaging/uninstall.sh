#!/usr/bin/env bash
set -euo pipefail

PREFIX="${PREFIX:-/usr/local}"
BIN_DIR="${PREFIX}/bin"
DESKTOP_DIR="${DESKTOP_DIR:-${PREFIX}/share/applications}"
ICONS_DIR="${ICONS_DIR:-${PREFIX}/share/icons/hicolor/scalable/apps}"
LICENSES_DIR="${LICENSES_DIR:-${PREFIX}/share/licenses/mixtape}"

if [ -e "${BIN_DIR}" ] && [ ! -w "${BIN_DIR}" ] && [ "${EUID}" -ne 0 ]; then
  echo "error: ${BIN_DIR} is not writable; run with sudo or set PREFIX=\"\$HOME/.local\"" >&2
  exit 1
fi

echo "==> Removing Mixtape from ${PREFIX}..."
rm -f "${BIN_DIR}/mixtape" "${BIN_DIR}/mixtape-gui"
rm -f "${DESKTOP_DIR}/mixtape-gui.desktop"
rm -f "${ICONS_DIR}/mixtape.svg"
rm -rf "${LICENSES_DIR}"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${DESKTOP_DIR}" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q "$(dirname "$(dirname "${ICONS_DIR}")")" >/dev/null 2>&1 || true
fi

echo "Removed Mixtape."
