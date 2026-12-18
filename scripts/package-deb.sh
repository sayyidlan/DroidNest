#!/usr/bin/env bash
# Package DroidNest as a Debian/Ubuntu .deb (amd64).
# Output: dist/DroidNest_1.1.1_amd64.deb
# Uses the release binary if present, else builds it.
# The Android runtime is NOT in the package: first launch downloads
# Google's official components into ~/.config/droidnest/runtime
# (/usr/bin is root-owned, so the app falls back to the data dir).
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=1.1.1
BIN=target/x86_64-unknown-linux-gnu/release/DroidNest
if [ ! -x "$BIN" ]; then
  cargo build --release --target x86_64-unknown-linux-gnu
fi
"$BIN" --version

STAGE=dist/deb-stage
rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" \
         "$STAGE/usr/bin" \
         "$STAGE/usr/share/applications" \
         "$STAGE/usr/share/doc/droidnest"

install -m 0755 "$BIN" "$STAGE/usr/bin/DroidNest"
install -m 0644 packaging/linux/droidnest.desktop \
  "$STAGE/usr/share/applications/droidnest.desktop"
install -m 0644 packaging/debian/copyright \
  "$STAGE/usr/share/doc/droidnest/copyright"
install -m 0644 README.md "$STAGE/usr/share/doc/droidnest/README.md"

# Icons: hicolor sizes from assets/, decoded from the embedded
# base64 logo when assets/ is absent (fresh CI checkout).
for size in 64 128 256 512; do
  dir="$STAGE/usr/share/icons/hicolor/${size}x${size}/apps"
  mkdir -p "$dir"
  if [ -f "assets/logo-${size}.png" ]; then
    install -m 0644 "assets/logo-${size}.png" "$dir/droidnest.png"
  elif [ "$size" = 512 ]; then
    python3 -c "import base64,gzip,sys; open(sys.argv[1],'wb').write(gzip.decompress(base64.b64decode(open('src/assets_data/logo.b64').read())))" \
      "$dir/droidnest.png"
  fi
done

# Installed-Size in KiB, as dpkg expects.
SIZE_KB=$(du -sk --exclude=DEBIAN "$STAGE" | cut -f1)
sed "s/^Version:.*/Version: $VERSION/" packaging/debian/control \
  > "$STAGE/DEBIAN/control"
echo "Installed-Size: $SIZE_KB" >> "$STAGE/DEBIAN/control"
install -m 0755 packaging/debian/postinst "$STAGE/DEBIAN/postinst"
install -m 0755 packaging/debian/postrm "$STAGE/DEBIAN/postrm"

chmod 0755 "$STAGE" "$STAGE/DEBIAN"
find "$STAGE/usr" -type d -exec chmod 0755 {} +

mkdir -p dist
OUT="dist/DroidNest_${VERSION}_amd64.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$OUT"
rm -rf "$STAGE"
sha256sum "$OUT"
ls -lh "$OUT"
