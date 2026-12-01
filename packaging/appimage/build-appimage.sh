#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-$(grep -m1 '^version = ' "${ROOT_DIR}/Cargo.toml" | cut -d'"' -f2)}"
TARGET_DIR="${2:-${ROOT_DIR}/target/release}"
OUT_DIR="${3:-${ROOT_DIR}/dist}"

for bin in mixtape mixtape-gui; do
  if [ ! -x "${TARGET_DIR}/${bin}" ]; then
    echo "error: missing release binary ${TARGET_DIR}/${bin}" >&2
    exit 1
  fi
done

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "${WORK_DIR}"' EXIT
APP_DIR="${WORK_DIR}/mixtape.AppDir"

mkdir -p \
  "${APP_DIR}/usr/bin" \
  "${APP_DIR}/usr/share/applications" \
  "${APP_DIR}/usr/share/icons/hicolor/scalable/apps" \
  "${APP_DIR}/usr/share/licenses/mixtape"

install -Dm755 "${TARGET_DIR}/mixtape" "${APP_DIR}/usr/bin/mixtape"
install -Dm755 "${TARGET_DIR}/mixtape-gui" "${APP_DIR}/usr/bin/mixtape-gui"

install -Dm644 "${ROOT_DIR}/contrib/mixtape.svg" \
  "${APP_DIR}/usr/share/icons/hicolor/scalable/apps/mixtape.svg"
install -Dm644 "${ROOT_DIR}/contrib/mixtape.svg" "${APP_DIR}/mixtape.svg"
install -Dm644 "${ROOT_DIR}/crates/mixtape-gui/assets/icon.png" "${APP_DIR}/mixtape.png"
install -Dm644 "${ROOT_DIR}/crates/mixtape-gui/assets/icon.png" "${APP_DIR}/.DirIcon"
install -Dm644 "${ROOT_DIR}/LICENSE" "${APP_DIR}/usr/share/licenses/mixtape/LICENSE"

sed 's|^Exec=.*|Exec=mixtape-gui|' "${ROOT_DIR}/contrib/mixtape-gui.desktop" \
  > "${APP_DIR}/mixtape-gui.desktop"
install -Dm644 "${APP_DIR}/mixtape-gui.desktop" \
  "${APP_DIR}/usr/share/applications/mixtape-gui.desktop"

cat > "${APP_DIR}/AppRun" <<'EOF'
#!/bin/sh
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
export PATH="${HERE}/usr/bin:${PATH}"

CALLED="$(basename "$0")"
case "${CALLED}" in
  mixtape|mixtape-gui)
    exec "${HERE}/usr/bin/${CALLED}" "$@"
    ;;
esac

case "${1:-}" in
  mixtape|mixtape-gui)
    BIN="$1"
    shift
    exec "${HERE}/usr/bin/${BIN}" "$@"
    ;;
  *)
    exec "${HERE}/usr/bin/mixtape-gui" "$@"
    ;;
esac
EOF
chmod 0755 "${APP_DIR}/AppRun"

if command -v appimagetool >/dev/null 2>&1; then
  APPIMAGETOOL="$(command -v appimagetool)"
else
  APPIMAGETOOL="${WORK_DIR}/appimagetool"
  curl -fsSL \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage" \
    -o "${APPIMAGETOOL}"
  chmod 0755 "${APPIMAGETOOL}"
fi

mkdir -p "${OUT_DIR}"
OUT_PATH="${OUT_DIR}/mixtape-${VERSION}-x86_64.AppImage"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "${APPIMAGETOOL}" "${APP_DIR}" "${OUT_PATH}"
chmod 0755 "${OUT_PATH}"
echo "Built ${OUT_PATH}"
