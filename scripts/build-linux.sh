#!/usr/bin/env bash
# Build + package DroidNest for Linux x86_64.
# Output: dist/DroidNest-v1.1.1-linux-x86_64.tar.gz
# Runtime deps: glibc, OpenSSL 3, libGL/EGL, libX11/libwayland,
# libxkbcommon + libxkbcommon-x11 (desktop), KVM (/dev/kvm) for the
# Android emulator. The Android runtime itself is downloaded
# in-app on first launch (Google official components).
set -euo pipefail
cd "$(dirname "$0")/.."

cargo test --target x86_64-unknown-linux-gnu
cargo build --release --target x86_64-unknown-linux-gnu

BIN=target/x86_64-unknown-linux-gnu/release/DroidNest
"$BIN" --version
"$BIN" --check-runtime || true

STAGE=dist/DroidNest-linux-x86_64
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp "$BIN" "$STAGE/DroidNest"
chmod +x "$STAGE/DroidNest"
cp README.md LICENSE "$STAGE/"
if [ -f assets/logo.png ]; then cp assets/logo.png "$STAGE/"; else python3 -c "import base64,gzip,sys; open(sys.argv[1],'wb').write(gzip.decompress(base64.b64decode(open('src/assets_data/logo.b64').read())))" "$STAGE/logo.png"; fi
cp packaging/linux/droidnest.desktop "$STAGE/"
cp packaging/linux/install.sh "$STAGE/"
chmod +x "$STAGE/install.sh"
tar -czf dist/DroidNest-v1.1.1-linux-x86_64.tar.gz -C dist DroidNest-linux-x86_64
sha256sum dist/DroidNest-v1.1.1-linux-x86_64.tar.gz
ls -lh dist/DroidNest-v1.1.1-linux-x86_64.tar.gz
