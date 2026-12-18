#!/usr/bin/env bash
# Package DroidNest as an AppImage (x86_64).
# Output: dist/DroidNest-1.1.1-x86_64.AppImage
# Uses the release binary if present, else builds it.
# Bundles libssl/libcrypto (the only non-core libs the binary links).
# GL/EGL/X11/Wayland/xkbcommon are dlopen'ed and driver-coupled, so
# they stay on the host (same set the .deb Depends on). KVM
# (/dev/kvm) is needed for the Android emulator. The Android runtime
# is NOT in the AppImage: first launch downloads Google's official
# components into ~/.config/droidnest/runtime (the AppImage mount is
# read-only, so the app falls back to the data dir).
set -euo pipefail
umask 022
cd "$(dirname "$0")/.."

VERSION=1.1.1
BIN=target/x86_64-unknown-linux-gnu/release/DroidNest
if [ ! -x "$BIN" ]; then
  cargo build --release --target x86_64-unknown-linux-gnu
fi
"$BIN" --version

APPDIR=dist/DroidNest.AppDir
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/lib" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/doc/droidnest"

install -m 0755 "$BIN" "$APPDIR/usr/bin/DroidNest"
install -m 0644 README.md "$APPDIR/usr/share/doc/droidnest/README.md"
install -m 0644 LICENSE "$APPDIR/usr/share/doc/droidnest/LICENSE"

# Bundle OpenSSL 3 (linked, not core). Resolve through ldconfig so
# this works on Debian/Ubuntu multiarch and plain /usr/lib layouts.
for lib in libssl.so.3 libcrypto.so.3; do
  src=$(ldconfig -p | awk -v l="$lib" '$1 == l {print $NF; exit}')
  if [ -n "${src:-}" ] && [ -f "$src" ]; then
    cp -L "$src" "$APPDIR/usr/lib/$lib"
  else
    echo "warning: $lib not found on this system, not bundled" >&2
  fi
done

# Desktop file: AppImage root copy (Exec must match the binary name)
# plus the usual usr/share location.
sed 's/^Exec=.*/Exec=DroidNest/' packaging/linux/droidnest.desktop \
  > "$APPDIR/droidnest.desktop"
install -m 0644 "$APPDIR/droidnest.desktop" \
  "$APPDIR/usr/share/applications/droidnest.desktop"

# Icons: root droidnest.png + .DirIcon, hicolor sizes when available.
# Decoded from the embedded base64 logo when assets/ is absent
# (fresh CI checkout), same as package-deb.sh.
for size in 64 128 256 512; do
  dir="$APPDIR/usr/share/icons/hicolor/${size}x${size}/apps"
  mkdir -p "$dir"
  if [ -f "assets/logo-${size}.png" ]; then
    install -m 0644 "assets/logo-${size}.png" "$dir/droidnest.png"
  elif [ "$size" = 512 ]; then
    python3 -c 'import base64,gzip,sys; open(sys.argv[1],"wb").write(gzip.decompress(base64.b64decode(open("src/assets_data/logo.b64").read())))' \
      "$dir/droidnest.png"
  fi
done
if [ -f assets/logo-256.png ]; then
  install -m 0644 assets/logo-256.png "$APPDIR/droidnest.png"
else
  cp "$APPDIR/usr/share/icons/hicolor/512x512/apps/droidnest.png" \
     "$APPDIR/droidnest.png"
fi
ln -sf droidnest.png "$APPDIR/.DirIcon"

cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="$HERE/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$HERE/usr/bin/DroidNest" "$@"
EOF
chmod +x "$APPDIR/AppRun"
chmod -R a+rX "$APPDIR"
chmod a+rx "$APPDIR/AppRun" "$APPDIR/usr/bin/DroidNest"

# appimagetool: use PATH, else download the official continuous build
# to a cache dir. --appimage-extract-and-run avoids needing FUSE
# (absent in most CI containers and this VM).
TOOL=$(command -v appimagetool || true)
if [ -z "$TOOL" ]; then
  CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/droidnest"
  mkdir -p "$CACHE"
  TOOL="$CACHE/appimagetool-x86_64.AppImage"
  if [ ! -x "$TOOL" ]; then
    curl -fL -o "$TOOL.tmp" \
      https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
    chmod +x "$TOOL.tmp"
    mv "$TOOL.tmp" "$TOOL"
  fi
fi

mkdir -p dist
OUT="dist/DroidNest-${VERSION}-x86_64.AppImage"
rm -f "$OUT"
ARCH=x86_64 "$TOOL" --appimage-extract-and-run "$APPDIR" "$OUT"
chmod +x "$OUT"
rm -rf "$APPDIR"
sha256sum "$OUT"
ls -lh "$OUT"
