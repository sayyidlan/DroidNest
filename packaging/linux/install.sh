#!/usr/bin/env bash
# Install DroidNest for the current user: ~/.local/opt/droidnest
# plus a desktop entry. The Android runtime downloads in-app on
# first launch and lives next to the binary (runtime/ folder),
# so the install dir must stay user-writable.
set -euo pipefail
SRC="$(cd "$(dirname "$0")" && pwd)"
DEST="$HOME/.local/opt/droidnest"
# Migrate a pre-rename install (runtime/ lives inside it).
if [ ! -d "$DEST" ] && [ -d "$HOME/.local/opt/windroid" ]; then
  mv "$HOME/.local/opt/windroid" "$DEST"
fi
mkdir -p "$DEST" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/256x256/apps"
cp "$SRC/DroidNest" "$DEST/DroidNest"
chmod +x "$DEST/DroidNest"
cp "$SRC/logo.png" "$HOME/.local/share/icons/hicolor/256x256/apps/droidnest.png" 2>/dev/null || true
sed "s|^Exec=.*|Exec=$DEST/DroidNest|" "$SRC/droidnest.desktop" > "$HOME/.local/share/applications/droidnest.desktop"
echo "Installed to $DEST/DroidNest"
echo "KVM check: ls -l /dev/kvm (you need read/write; usually: sudo usermod -aG kvm \$USER, then re-login)"
"$DEST/DroidNest" --version
