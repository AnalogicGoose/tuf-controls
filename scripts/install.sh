#!/usr/bin/env bash
set -euo pipefail

REPO="${TUF_CONTROLS_UPDATE_REPO:-AnalogicGoose/tuf-controls}"
ARCH="$(uname -m)"
INSTALL_DIR="${HOME}/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}"
INSTALL_UDEV=0

for arg in "$@"; do
    case "$arg" in
        --udev) INSTALL_UDEV=1 ;;
        -h|--help)
            echo "Usage: install.sh [--udev]"
            echo "Installs tuf-controls and tuf-controls-gui into ~/.local/bin."
            echo "Pass --udev to also install /etc/udev/rules.d/90-tuf-controls.rules (requires sudo)."
            exit 0
            ;;
        *)
            echo "Unknown option: $arg" >&2
            exit 1
            ;;
    esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TMP_DIR=""
SRC_DIR=""

cleanup() {
    if [[ -n "$TMP_DIR" && -d "$TMP_DIR" ]]; then
        rm -rf "$TMP_DIR"
    fi
}
trap cleanup EXIT

if [[ -f "${SCRIPT_DIR}/tuf-controls" && -f "${SCRIPT_DIR}/tuf-controls-gui" ]]; then
    SRC_DIR="$SCRIPT_DIR"
else
    TMP_DIR="$(mktemp -d)"
    ARCHIVE_NAME="tuf-controls-linux-${ARCH}.tar.gz"
    API_URL="https://api.github.com/repos/${REPO}/releases/latest"
    echo "Fetching latest release from ${REPO}..."
    DOWNLOAD_URL="$(curl -fsSL -H "Accept: application/vnd.github+json" "$API_URL" \
        | grep -Eo "https://[^\"]+${ARCHIVE_NAME}" | head -n 1 || true)"

    if [[ -z "$DOWNLOAD_URL" ]]; then
        echo "Error: could not find ${ARCHIVE_NAME} in latest GitHub release." >&2
        exit 1
    fi

    echo "Downloading ${ARCHIVE_NAME}..."
    curl -fsSL -o "${TMP_DIR}/${ARCHIVE_NAME}" "$DOWNLOAD_URL"
    tar -xzf "${TMP_DIR}/${ARCHIVE_NAME}" -C "$TMP_DIR"
    SRC_DIR="$(find "$TMP_DIR" -maxdepth 2 -type f -name "tuf-controls" -printf '%h\n' | head -n 1)"
fi

mkdir -p "$INSTALL_DIR" "${DATA_DIR}/icons/hicolor/scalable/apps" "${DATA_DIR}/applications"

install -Dm755 "${SRC_DIR}/tuf-controls" "${INSTALL_DIR}/tuf-controls"
install -Dm755 "${SRC_DIR}/tuf-controls-gui" "${INSTALL_DIR}/tuf-controls-gui"

if [[ -f "${SRC_DIR}/tuf-controls.svg" ]]; then
    install -Dm644 "${SRC_DIR}/tuf-controls.svg" "${DATA_DIR}/icons/hicolor/scalable/apps/tuf-controls.svg"
fi

if [[ -f "${SRC_DIR}/tuf-controls.desktop" ]]; then
    sed "s|^Exec=.*|Exec=${INSTALL_DIR}/tuf-controls-gui|" "${SRC_DIR}/tuf-controls.desktop" \
        > "${DATA_DIR}/applications/tuf-controls.desktop"
fi

if [[ "$INSTALL_UDEV" -eq 1 && -f "${SRC_DIR}/90-tuf-controls.rules" ]]; then
    echo "Installing udev rules to /etc/udev/rules.d/90-tuf-controls.rules (sudo required)..."
    sudo install -Dm644 "${SRC_DIR}/90-tuf-controls.rules" /etc/udev/rules.d/90-tuf-controls.rules
    sudo udevadm control --reload-rules
    sudo udevadm trigger --subsystem-match=power_supply --subsystem-match=leds --subsystem-match=firmware-attributes --subsystem-match=platform --subsystem-match=input || true
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "${DATA_DIR}/icons/hicolor" >/dev/null 2>&1 || true
fi

if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 >/dev/null 2>&1 || true
fi

echo "Installed tuf-controls and tuf-controls-gui to ${INSTALL_DIR}"
case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *) echo "Note: add ${INSTALL_DIR} to your PATH to run 'tuf-controls' from any shell." ;;
esac
