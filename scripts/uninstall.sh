#!/usr/bin/env bash
set -euo pipefail

INSTALL_DIR="${HOME}/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}"
CONFIG_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}"

rm -f "${INSTALL_DIR}/tuf-controls" \
      "${INSTALL_DIR}/tuf-controls-gui" \
      "${DATA_DIR}/icons/hicolor/scalable/apps/tuf-controls.svg" \
      "${DATA_DIR}/applications/tuf-controls.desktop" \
      "${CONFIG_DIR}/autostart/tuf-controls.desktop"

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "${DATA_DIR}/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Removed user-local tuf-controls installation."
echo "If you installed udev rules manually, remove them with:"
echo "  sudo rm -f /etc/udev/rules.d/90-tuf-controls.rules && sudo udevadm control --reload-rules"
