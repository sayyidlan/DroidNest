# DroidNest macOS build — honest status

Date of this note: 2026-12-12. Project: Rust/egui app, binary `DroidNest`,
version 1.1.0 (from `Cargo.toml`).

**Short version:** there is no macOS binary yet, and one cannot be produced
in the Linux VM this project is developed in. The scripts in `scripts/`
build and package the app on a real Mac. Anything claiming a Mac build
came out of the Linux VM would be fake.

## What exists

- `scripts/build-macos.sh` — run on a Mac: installs the Rust targets,
  builds `aarch64-apple-darwin` (Apple Silicon) and
  `x86_64-apple-darwin` (Intel), then packages.
- `scripts/package-macos.sh` — makes `DroidNest.app` per arch plus a
  universal (`lipo`) bundle, with `Info.plist`, an `AppIcon.icns`
  generated from `assets/logo.png` (512×512) via `sips`/`iconutil`, and
  `.zip` + `.tar.gz` archives under `dist/macos/`.
- Signing/notarization in the packaging script are **off by default and
  env-gated** (`SIGN_IDENTITY`, `NOTARIZE=1`, see script headers).

## What was verified in the Linux VM (2026-12-12)

- `rustup target add aarch64-apple-darwin x86_64-apple-darwin` succeeded
  (rustc/cargo 1.100.1, in `~/.cargo/bin`, not on the default `PATH`).
  Installing a target only adds Rust std for that platform — it does
  **not** provide Apple's SDK, frameworks, or linker.
- No `zig`, no osxcross, no macOS SDK, no `codesign`/`xcrun`/`lipo`/
  `sips`/`iconutil` in the VM. `clang` 23 and `ld.lld` are present and
  clang knows the arm64/x86_64 code generators, but that is not enough
  (see blockers).
- `cargo check --target aarch64-apple-darwin` was attempted in a throwaway
  copy under `/tmp` (real tree untouched). Result: **failed (exit 101)**,
  but not in Rust code — pure-Rust dependencies (winit, glutin,
  objc2-app-kit, security-framework-sys, egui, …) type-checked fine
  against the darwin target until the first C dependency, `lzma-sys`
  (from `xz2` static), whose build script invokes `cc` with
  `-arch arm64 -mmacosx-version-min=11.0`. Host gcc rejects both flags
  (`cc: error: unrecognized command-line option '-arch'`). Retrying with
  `CC_aarch64_apple_darwin="clang --target=arm64-apple-darwin"` also
  failed: clang has no macOS libc headers without the SDK
  (`fatal error: 'bits/libc-header-start.h' file not found` — it fell
  back to Linux headers). The DroidNest crate itself was never reached,
  so this says nothing yet about whether `src/` compiles for macOS.
  (First attempt also filled the VM's 512 MB `/tmp` tmpfs; artifacts
  were redirected and cleaned up.)
- The build/package scripts refuse to run on Linux (`uname` check) and
  pass `bash -n`. They have **not** been run on a real Mac yet, so treat
  the first Mac run as a test, not a release.

## Blockers, in order

### 1. Apple SDK + frameworks (the hard blocker for Linux cross-compile)

Linking a macOS GUI binary needs Apple's SDK: framework headers/stubs for
AppKit/Cocoa, OpenGL (eframe/glow), Security (ureq `native-tls` →
security-framework), CoreFoundation, etc., plus `libSystem`. The SDK is
distributed only with Xcode / Xcode Command Line Tools on a Mac, under
Apple's license; it cannot be legally redistributed or downloaded onto
Linux. osxcross works only if you extract an SDK from a Mac you own —
there is no Mac here, so that route is closed too.

`zig cc` / cargo-zigbuild can cross-link simple C/Rust programs for macOS
because zig ships libc headers and `libSystem` stubs, but it does not
ship the full AppKit/OpenGL/Security framework stubs this app needs, and
zig is not installed in the VM. Even if a binary linked, it would be
untestable here. Not a viable path for a release; not attempted beyond
checking availability.

### 2. Linker

Rust's `*-apple-darwin` targets expect Apple's linker (`ld64`, via `cc`
on a Mac) with SDK search paths. The VM's GNU `cc`/gcc cannot emit Mach-O
at all; `ld.lld` can emit Mach-O but still needs the SDK frameworks from
blocker 1. `cargo check` does not link the final binary, which is why a
check can get further than a build — a passing check would **not** mean
a Mac binary exists.

### 3. Code signing — $99/year Developer Program

- Ad-hoc signing (`codesign --sign -`, the script default) is free and
  lets the app run on the Mac that built it. On anyone else's Mac,
  Gatekeeper blocks/warns ("cannot be opened because the developer
  cannot be verified" / "damaged" for quarantined downloads).
- Distributing without scary warnings requires a **Developer ID
  Application** certificate, which requires Apple Developer Program
  membership: **US$99/year**, tied to a real Apple ID (individual or
  organization). There is no free tier for Developer ID.
- Workaround for testers without signing: right-click → Open, or
  `xattr -dr com.apple.quarantine /Applications/DroidNest.app`.
  Fine for a few testers, not a public release.

### 4. Notarization

Since macOS 10.15, Developer-ID apps downloaded from the internet also
need **notarization**: upload to Apple's notary service
(`xcrun notarytool submit --wait`), then staple the ticket
(`xcrun stapler staple`). Requires the same paid membership, hardened
runtime (`--options runtime`, already in the script when
`SIGN_IDENTITY` is set), and an app-specific password or App Store
Connect API key. The script does this only with `NOTARIZE=1`.

### 5. Gatekeeper summary for users

| Build | First launch on another Mac |
|---|---|
| Ad-hoc signed (default) | Blocked/warned; right-click → Open or clear quarantine |
| Developer ID, not notarized | Warned/blocked on modern macOS |
| Developer ID + notarized + stapled | Opens normally |

### 6. The app itself is not the whole product

- `runtime.zip` (~1.36 GB Android runtime) is **not** bundled by the
  packaging script. The current runtime contains Windows QEMU binaries;
  a macOS runtime (QEMU for macOS arm64/x86_64, hvf acceleration instead
  of WHPX, macOS adb, etc.) must be built separately. A Mac `.app`
  without it is a shell that cannot start Android.
- Code porting (Windows-specific paths/process handling) is being done
  separately; these scripts assume `cargo build` succeeds on a Mac.
- Icon: `assets/logo.png` is 512×512, so the `.icns` tops out at
  512px (no fake upscaled 1024px slot). Supply a 1024×1024 source for a
  sharper Retina icon.
- Deployment target defaults to macOS 11.0 (first Apple Silicon release);
  override with `MACOSX_DEPLOYMENT_TARGET`.

## How to build on a real Mac

```sh
xcode-select --install          # once
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # once
git clone <repo> && cd windroid-rust
./scripts/build-macos.sh        # both arches + universal, ad-hoc signed
ls dist/macos/
```

Signed + notarized release (paid Developer account required):

```sh
xcrun notarytool store-credentials windroid-notary \
  --apple-id you@example.com --team-id TEAMID \
  --password <app-specific-password>          # once

SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
NOTARIZE=1 NOTARY_PROFILE=windroid-notary \
  ./scripts/build-macos.sh
```

## CI alternative (no Mac owned)

GitHub Actions `macos-14`/`macos-15` runners are real Macs with Xcode;
a workflow running `scripts/build-macos.sh` there would produce genuine
ad-hoc-signed bundles. Signing/notarization in CI additionally needs the
Developer ID certificate + notary credentials stored as secrets — still
gated on the $99 membership. (No workflow file was added here; ask if
wanted.)
