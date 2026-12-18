#!/usr/bin/env bash
# Build DroidNest for macOS (Apple Silicon + Intel) and package .app bundles.
#
# MUST run on a real Mac with Xcode Command Line Tools installed.
# There is no supported way to produce a distributable macOS binary from
# Linux without Apple's SDK (see ../docs-macos-build.md).
#
# Usage:
#   ./scripts/build-macos.sh                 # both arches + universal, ad-hoc signed
#   ARCHS="aarch64" ./scripts/build-macos.sh # Apple Silicon only
#   ARCHS="x86_64"  ./scripts/build-macos.sh # Intel only
#
# Optional code signing / notarization (off by default, env-gated):
#   SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
#     ./scripts/build-macos.sh
#   SIGN_IDENTITY="Developer ID Application: ..." NOTARIZE=1 \
#     NOTARY_PROFILE=droidnest-notary ./scripts/build-macos.sh
#   # NOTARY_PROFILE is a keychain profile created once with:
#   #   xcrun notarytool store-credentials droidnest-notary \
#   #     --apple-id you@example.com --team-id TEAMID --password <app-specific-password>
#   # Alternatively set APPLE_ID + APPLE_TEAM_ID + APPLE_APP_PASSWORD.
#
# Other env:
#   VERSION                  override version (default: parsed from Cargo.toml)
#   BUNDLE_ID                default io.github.sayyidlan.droidnest
#   MACOSX_DEPLOYMENT_TARGET default 11.0 (first release with Apple Silicon)
#   ENTITLEMENTS             path to an entitlements plist (optional)
#   SKIP_PACKAGE=1           only cargo build, no .app / archives
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"

if [ "$(uname -s)" != "Darwin" ]; then
  echo "error: this script must run on macOS (found $(uname -s))." >&2
  echo "Cross-compiling a distributable DroidNest.app from Linux is not" >&2
  echo "supported: it needs Apple's macOS SDK, frameworks and linker." >&2
  echo "See docs-macos-build.md." >&2
  exit 1
fi

for tool in cargo rustup xcrun sips iconutil lipo ditto codesign; do
  command -v "$tool" >/dev/null 2>&1 || {
    echo "error: '$tool' not found." >&2
    case "$tool" in
      cargo|rustup) echo "Install Rust: https://rustup.rs" >&2 ;;
      *) echo "Install Xcode Command Line Tools: xcode-select --install" >&2 ;;
    esac
    exit 1
  }
done
xcode-select -p >/dev/null 2>&1 || {
  echo "error: Xcode Command Line Tools not selected. Run: xcode-select --install" >&2
  exit 1
}

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
ARCHS="${ARCHS:-aarch64 x86_64}"

targets=()
for arch in $ARCHS; do
  case "$arch" in
    aarch64|arm64) targets+=("aarch64-apple-darwin") ;;
    x86_64)        targets+=("x86_64-apple-darwin") ;;
    *) echo "error: unknown arch '$arch' (use aarch64 and/or x86_64)" >&2; exit 1 ;;
  esac
done

echo "==> Ensuring Rust targets: ${targets[*]}"
rustup target add "${targets[@]}"

for target in "${targets[@]}"; do
  echo "==> cargo build --release --target $target (deployment target $MACOSX_DEPLOYMENT_TARGET)"
  cargo build --release --target "$target"
  bin="target/$target/release/DroidNest"
  [ -x "$bin" ] || { echo "error: expected binary $bin missing" >&2; exit 1; }
  file "$bin"
done

if [ "${SKIP_PACKAGE:-0}" = "1" ]; then
  echo "==> SKIP_PACKAGE=1, done (binaries under target/*/release/DroidNest)"
  exit 0
fi

echo "==> Packaging .app bundles"
ARCHS="$ARCHS" "$ROOT/scripts/package-macos.sh"
