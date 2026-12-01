#!/usr/bin/env bash
set -euo pipefail

# Universal tarball installer for Mixtape (works with sudo or PREFIX="$HOME/.local")
PREFIX="${PREFIX:-/usr/local}"
BIN_DIR="${PREFIX}/bin"
DESKTOP_DIR="${DESKTOP_DIR:-${PREFIX}/share/applications}"
ICONS_DIR="${ICONS_DIR:-${PREFIX}/share/icons/hicolor/scalable/apps}"
LICENSES_DIR="${LICENSES_DIR:-${PREFIX}/share/licenses/mixtape}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [ -e "${PREFIX}" ] && [ ! -w "${PREFIX}" ] && [ "${EUID}" -ne 0 ]; then
  echo "error: ${PREFIX} is not writable; run with sudo or set PREFIX=\"\$HOME/.local\"" >&2
  exit 1
fi
if [ ! -e "${PREFIX}" ] && [ ! -w "$(dirname "${PREFIX}")" ] && [ "${EUID}" -ne 0 ]; then
  echo "error: cannot create ${PREFIX}; run with sudo or set PREFIX=\"\$HOME/.local\"" >&2
  exit 1
fi

find_file() {
  for cand in "$@"; do
    if [ -e "${cand}" ]; then
      printf '%s\n' "${cand}"
      return 0
    fi
  done
  return 1
}

BIN_CLI="$(find_file "${SCRIPT_DIR}/mixtape" "${SCRIPT_DIR}/../target/release/mixtape")" || {
  echo "error: missing 'mixtape' binary (build with cargo build --release --workspace first)" >&2
  exit 1
}
BIN_GUI="$(find_file "${SCRIPT_DIR}/mixtape-gui" "${SCRIPT_DIR}/../target/release/mixtape-gui")" || {
  echo "error: missing 'mixtape-gui' binary (build with cargo build --release --workspace first)" >&2
  exit 1
}

echo "==> Installing binaries to ${BIN_DIR}..."
install -Dm755 "${BIN_CLI}" "${BIN_DIR}/mixtape"
install -Dm755 "${BIN_GUI}" "${BIN_DIR}/mixtape-gui"

if DESKTOP_SRC="$(find_file \
  "${SCRIPT_DIR}/contrib/mixtape-gui.desktop" \
  "${SCRIPT_DIR}/mixtape-gui.desktop" \
  "${SCRIPT_DIR}/../contrib/mixtape-gui.desktop")"; then
  install -d "${DESKTOP_DIR}"
  sed "s|^Exec=.*|Exec=${BIN_DIR}/mixtape-gui|" "${DESKTOP_SRC}" \
    > "${DESKTOP_DIR}/mixtape-gui.desktop"
  chmod 0644 "${DESKTOP_DIR}/mixtape-gui.desktop"
fi

if ICON_SRC="$(find_file \
  "${SCRIPT_DIR}/contrib/mixtape.svg" \
  "${SCRIPT_DIR}/mixtape.svg" \
  "${SCRIPT_DIR}/../contrib/mixtape.svg")"; then
  install -Dm644 "${ICON_SRC}" "${ICONS_DIR}/mixtape.svg"
fi

if LICENSE_SRC="$(find_file "${SCRIPT_DIR}/LICENSE" "${SCRIPT_DIR}/../LICENSE")"; then
  install -Dm644 "${LICENSE_SRC}" "${LICENSES_DIR}/LICENSE"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${DESKTOP_DIR}" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q "$(dirname "$(dirname "${ICONS_DIR}")")" >/dev/null 2>&1 || true
fi

echo "Installed Mixtape:"
echo "  - CLI/TUI: ${BIN_DIR}/mixtape"
echo "  - GUI:     ${BIN_DIR}/mixtape-gui"
echo "  - Desktop: ${DESKTOP_DIR}/mixtape-gui.desktop"
