<div align="center">
  <img src="assets/logo.svg" alt="DroidNest logo" width="128" height="128">
  <h1>DroidNest</h1>
  <p><strong>Android with Play Store and root</strong><br>On Windows, Linux and macOS — like WSA, but with Play Store and root.</p>
  <p>
    <a href="https://github.com/sayyidlan/DroidNest/releases"><img src="https://img.shields.io/github/v/release/sayyidlan/DroidNest?label=Release&style=flat-square" alt="Release"></a>
    <a href="https://github.com/sayyidlan/DroidNest/releases"><img src="https://img.shields.io/github/downloads/sayyidlan/DroidNest/total?style=flat-square" alt="Downloads"></a>
    <img src="https://img.shields.io/badge/Windows%20%C2%B7%20Linux%20%C2%B7%20macOS-x64-0078D6?style=flat-square" alt="Windows · Linux · macOS">
    <img src="https://img.shields.io/badge/Android-11--17-3DDC84?style=flat-square" alt="Android 11 to 17">
    <img src="https://img.shields.io/badge/Rust-native-DEA584?style=flat-square" alt="Rust native">
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-yellow?style=flat-square" alt="License: MIT"></a>
  </p>
  <p>
    <a href="https://droidnest.us.ci/">Website</a> ·
    <a href="https://github.com/sayyidlan/DroidNest/releases">Download</a> ·
    <a href="https://discord.gg/Qmt93kEBf">Discord</a>
  </p>
  <p><strong>English</strong> | <a href="README.zh-CN.md">简体中文</a></p>
</div>

Android with Play Store and root — on Windows, Linux and macOS.
Formerly WinDroid — renamed to DroidNest because it is no longer
Windows-only. Website: https://droidnest.us.ci/.
A single native executable, no Electron, no webview. UI is
egui/eframe with a warm editorial theme (暖阳 light / 深夜 dark,
auto-switching by time of day).

## Download (v1.1.1)

Get it from [GitHub Releases](https://github.com/sayyidlan/DroidNest/releases)
(tag `v1.1.1`):

- Windows: [`DroidNest.exe`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest.exe) (~11 MB) + [`runtime.zip`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/runtime.zip) (~1.74 GB Android runtime; the app/installer fetch it automatically)
- Linux x86_64: [`DroidNest_1.1.1_amd64.deb`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest_1.1.1_amd64.deb) (Debian/Ubuntu) or [`DroidNest-v1.1.1-linux-x86_64.tar.gz`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest-v1.1.1-linux-x86_64.tar.gz) (any distro) or [`DroidNest-1.1.1-x86_64.AppImage`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest-1.1.1-x86_64.AppImage) (AppImage, no install)
- macOS (Apple Silicon + Intel): [`DroidNest-1.1.1-macos-universal.zip`](https://github.com/sayyidlan/DroidNest/releases/download/v1.1.1/DroidNest-1.1.1-macos-universal.zip)
  (universal `.app`; arm64/x86_64 packages also on the release page)

Website: https://droidnest.us.ci/ · Community: https://discord.gg/Qmt93kEBf

## Install

### Windows

**One-line install** — paste into PowerShell:

```powershell
irm https://droidnest.us.ci/install.ps1 | iex
```

Manual: uninstall ApkStart first (it conflicts), put `runtime.zip`
in the same folder as `DroidNest.exe` — or skip it and let the app
download the runtime on first run — then run `DroidNest.exe`.

### Linux

Debian/Ubuntu:

```sh
sudo apt install ./DroidNest_1.1.1_amd64.deb
```

Any distro (AppImage, no install):

```sh
chmod +x DroidNest-1.1.1-x86_64.AppImage
./DroidNest-1.1.1-x86_64.AppImage
```

Any distro (tarball):

```sh
tar -xzf DroidNest-v1.1.1-linux-x86_64.tar.gz
cd DroidNest-linux-x86_64 && ./install.sh   # or just run ./DroidNest
```

Needs KVM: read/write access to `/dev/kvm`
(`sudo usermod -aG kvm $USER`, then log in again), plus OpenSSL 3 and a desktop (X11/Wayland + GL; Debian/Ubuntu:
`libssl3 libgl1 libegl1 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libx11-6`). The Windows `runtime.zip` cannot
run on Linux, so on first launch the app downloads Google's
official emulator + platform-tools + Android 14 Play system image
(~1.9 GB, resumable, size-verified) and assembles the same
`runtime/` folder next to the binary. Settings/Android data:
`~/.config/droidnest`.

### macOS

Download `DroidNest-1.1.1-macos-universal.zip`, unzip and drag
`DroidNest.app` to Applications (Apple Silicon and Intel both
supported). The app is ad-hoc signed, not notarized, so the first
launch needs right-click → Open (Gatekeeper). Runtime download works
the same as Linux. Settings/Android data:
`~/Library/Application Support/DroidNest`.

## Features

- **Written in Rust** — a single native exe, no Electron, fast to start.
- **Play Store by default** — Android 14 Google Play image; sign in and
  install apps normally. A Lab switch flips back to plain AOSP.
- **Magisk root, one click** — automatic patching, reversible toggle.
- **Keyboard** — type with your computer keyboard directly in the Android window, or use the stock on-screen keyboard (Google Pinyin / Gboard).
- **Key mapping (Windows)** — BlueStacks-style: map keyboard keys to
  taps on the Android screen in Settings → Lab, with one profile per
  app plus an all-apps fallback profile; the active profile follows
  the Android foreground app automatically. A mapping can be a tap or
  a fixed 0.6-second long-press. Mappings only fire while the Android
  window is focused, and keys are never swallowed — Android still
  receives the keypress too. On Linux and macOS the editor and saved
  profiles are there, but key capture is not available yet.
- **Choose your Android version** — Android 14 is bundled; Android 13
  and Android 15 can be downloaded (about 1.4–2.3 GB each) and switched to
  in Settings → Runtime & environment. Android stops before switching,
  downloads are verified before anything changes, and each version
  keeps its own apps and data side by side: switching never deletes
  them, and switching back restores that version exactly as you left
  it. Apps are not carried across versions, though — install an app
  again inside the other version if you want it there. Separate
  Other Android versions packages are not on GitHub Releases yet, so DroidNest
  downloads Google's official Play system image for that version and
  assembles it with the bundled emulator (Android SDK license terms
  apply).
- **Lab** — Google environment switch, Magisk, shared folder, audio,
  driver options, clipboard/notification sync, backup/restore, proxy,
  gamepad, location simulation, screen recording and key mapping in
  Settings.

Proxy note: the Lab proxy option works with a local Clash/mihomo (or other) proxy already running on your computer — DroidNest only points Android at that local port. It does not include a proxy, nodes, or a subscription, and it is not affiliated with Clash/mihomo. You provide and run your own proxy.
- App list with real names/icons, drag-and-drop APK install, GPU
  acceleration with automatic fallback, camera & audio, two-way shared
  folder, fullscreen (F11), Lawnchair home screen, light/dark themes
  auto-switching by time of day, 16 UI languages (incl. Azerbaijani)
  with RTL support.

**Honest limits:** Per-app independent windows are not in v1.1.1 yet —
apps open inside the Android desktop window; per-app windows are on
the roadmap. Key-mapping capture is Windows-only for now (Linux/macOS
get the editor and saved profiles), and a "hold" mapping is a fixed
0.6-second long-press, not press-until-release. Other Android versions each
keep separate apps and data — nothing is deleted when you switch, but
apps do not move between versions.

It reuses the Electron build's runtime layout and Android data, so if you
already run DroidNest v0.6.18, your installed apps and data carry over.
It also works standalone:

- **Remembered / chosen runtime (first):** once a runtime is found,
  its folder is remembered and tried first on every launch, so
  moving `DroidNest.exe` never loses it. You can also pick the
  folder yourself in Settings → Runtime & environment → Runtime
  location (folder picker or typed path; validated before saving).
- **Same-folder runtime:** put `runtime.zip` or an unpacked
  `runtime\` folder (or `resources\runtime\`) next to `DroidNest.exe`.
  A zip is unpacked automatically and
  the compressed system images inside (`system.img.xz`,
  `vendor.img.gz`, `userdata.img.gz`) are expanded in place, with
  progress in the log panel. No Electron Full build needed.
- Fallbacks, in order: Electron `settings.json` (`runtime.dir`),
  sibling `DroidNest*` folders' `resources\runtime`,
  `%APPDATA%\DroidNest\runtime`.
- Android data: `%APPDATA%\DroidNest\avd\droidnest.avd` (shared AVD).
- Own settings: `%APPDATA%\DroidNest\rust-settings.json` (separate file so
  the two builds never fight).

## What works (v1.1.1)

v1.1.1 changes: the runtime location is remembered (moving the
exe no longer loses the runtime) and can be chosen manually in
Settings → Runtime & environment; duplicate log lines merge into
one ×N entry and window-enforcement actions log once per state
change; the emulator window starts on-screen at the position you
left it instead of half off-screen; every card, dialog, popup and
settings row now shares one box style (same radius, border and
padding) in both themes; settings scrolling is smooth again. Azerbaijani (Azərbaycan
dili) is the 16th UI language, with the full UI, manual, settings
and log translated. Key mapping
(Settings → Lab) maps keyboard keys to screen taps with per-app
profiles and an all-apps fallback, tap or fixed 0.6-second
long-press, firing only while the Android window is focused — key
capture is Windows-only, while Linux/macOS get the editor and saved
profiles; and you can switch Android versions (Settings → Runtime &
environment): Android 14 is bundled, Android 11, 12, 12L, 13, 15, 16, 16.1 and 17 (newest) download as
separate runtimes of about 1.4–2.3 GB each, Android stops before
switching, and every version keeps its own apps and data preserved
separately — switching back restores them, but apps are not carried
across versions. The separate Other Android versions packages are not on
GitHub Releases yet, so those versions are assembled from Google's
official Play system image plus the bundled emulator.

v1.1.0 changes (2026-12-13): auto-update check, one-click feedback
with auto-written issue, clipboard sync, notification forwarding,
backup/restore, local Clash/mihomo proxy link, gamepad, location
simulation, screen recording — plus a full audit fix pass (data
safety, no killing other people's emulators, single instance,
zip-slip/http-downgrade hardening, settings-row UI unification).

v1.0.0 changes:

- **Log hidden by default**; errors surface via status pill/cards.
- **ComboBox gray-slab root cause fixed**: `set_visuals` only wrote
  the currently-resolved (system) theme slot, so egui fell back to
  default visuals (gray 230) for dropdowns. Visuals are now written
  to both Light/Dark slots and the theme preference is pinned.
- **Manual restored to detailed** (12 sections, adapted to current
  features) in the CDS design language (soft cards, serif headings).
- **Complete UI translation**: every user-visible string follows the
  selected language (sidebar, apps, settings, onboarding, dialogs,
  theme names 暖阳/深夜 translated per language). Language picker
  also in Settings → Display.
- **Manual multilingual**: all 12 sections in every language.
- **15 languages + correct RTL**: added Uyghur, Bengali, Hindi,
  Malay, Kazakh (Cyrillic AND Arabic-script), Arabic. Embedded Noto
  subsets (Arabic/Bengali/Devanagari/Latin-Cyrillic, OFL). Arabic-
  script text is pre-shaped (presentation forms + lam-alef) and
  bidi-reordered in `src/rtl.rs` because egui cannot shape; layout
  mirrors fully (sidebar right, right-aligned text, mirrored
  settings/onboarding/title bar). Verified by unit tests + rendered
  sample image. Known limit: Bengali/Devanagari conjunct shaping
  (GSUB) is not applied by egui — readable, halant visible.
- **Runtime download**: no runtime found → 下载运行时 button
  (Apps page, onboarding, Settings) with progress %, speed and
  size. Resumable (.part + Range), silent native download, then
  auto-unpack/expand next to the exe. URL configurable in
  Settings → Runtime & environment; default queries the GitHub
  Release API and downloads the published `runtime.zip`
  (split `runtime.zip.part-*` assets are also understood).
- **No incomplete-package bugs**: every part verified against the
  exact size + SHA-256 from the release API (no guessed minimums);
  archive integrity checked before unpacking; each unpacked entry
  size-checked; expanded images verified as real ext4 (magic
  0xEF53) before being declared ready; partial/corrupt state
  detected on launch and offered repair instead of crash-looping.
- **.zst image expansion** (pure-Rust ruzstd) alongside .xz/.gz,
  for the slim runtime package (system.img.zst / vendor.img.zst).

Earlier v1.0.0 changes:

- **Real app icons actually extract now.** 0.7.4 grepped the APK
  listing for `ic_launcher`, but modern APKs obfuscate resource
  names (verified on the real Lawnchair APK: zero ic_launcher
  entries), so every tile stayed a letter placeholder. Now each APK
  is pulled and its binary Manifest + resources.arsc are parsed
  host-side to resolve the icon (adaptive icons composited),
  proven against the real Lawnchair APK in tests. First few
  icon successes/failures are logged with reasons.
- **App names cleaned up**: curated known-name table wins over raw
  dumpsys labels （文件 / Google / Chrome / 通讯录 / YouTube Music…),
  long names shrink instead of truncating with ….
- **Input methods filtered explicitly** (IME packages excluded even
  with a launcher entry — Pinyin no longer appears).
- **Lawnchair auto-default**: if Lawnchair is installed but not the
  default home (data reset reverts to Pixel), it's set as default
  on refresh and logged, so the pinned tile is Lawnchair.
- **Settings modal dim no longer stacks**: the dim layer is now a
  lower egui order than the card (same-order areas get raised on
  interaction, so the dim ended up above the card and grayed the
  whole UI after a few opens); clicking 设置 while open closes it.
- **Onboarding guide added**: first run only (returning users with
  an existing settings file + runtime skip it; Skip on every step).
  Step 1 language selection (English default; 中文/Deutsch/Español/
  Français/Português/Русский/Italiano, applies immediately to the
  flow), then welcome -> runtime setup (real same-folder deploy
  progress, re-detect when missing) -> options (Play Store default
  on, Magisk, Lawnchair install, 暖阳/深夜/auto theme — all saved;
  Lawnchair actually downloads+installs+becomes default on first
  boot) -> done. Same CDS design language: soft rounded card,
  hairlines, serif headings, both themes, frameless title bar.
- **「Rust 版」 branding removed** — this is the only version now;
  sidebar footer is just the version number.
- **Onboarding layout no longer overflows**: step content lives in
  a bounded scroll area inside the card and the footer (step dots +
  Skip/Back/Next) is pinned below it, so the 8-language list can
  never spill out of the card or slide under the buttons at any
  window size (all steps share the same bounded layout).
- **No console window popups, anywhere.** The Lawnchair download
  used to spawn PowerShell Invoke-WebRequest, which popped a visible
  console with a progress bar during onboarding. Downloads are now
  native HTTPS (ureq + rustls with bundled Mozilla roots, OS-store
  TLS as fallback), no child process at all,
  with percent progress in the onboarding UI. Every remaining spawn
  (adb, emulator, taskkill, the PowerShell CIM process listing)
  goes through `hidden_command` (CREATE_NO_WINDOW); the CIM call
  also passes `-WindowStyle Hidden` and silences progress.
- **Lawnchair first, then boot.** The APK is pre-downloaded
  silently during onboarding (progress shown; also at startup for
  returning users who opted in but haven't done first-boot setup).
  On first boot, Android is not presented as ready — no app list,
  no pending launch — until Lawnchair is installed and set as the
  default home, so the user never lands on Pixel Launcher first.
  Download/install failure logs and boot continues (never blocks
  forever).
- **Replay onboarding**: 设置 → 显示 → 「重新运行引导」 returns to
  the first-run guide without deleting the settings file.

- **Emulator window is no longer pushed behind DroidNest.** 0.7.4's
  z-order enforcement overshot ("为什么要压回后面"): he wants the
  Android screen visible and usable, just not pinned on top of
  everything and not half off-screen. The push-behind / grace-period
  counter-raise is removed entirely. The sweep now only clears
  WS_EX_TOPMOST whenever set (verified by reading the ex-style back,
  logged), clamps the window fully into the work area if partly
  off-screen (smallest move, z-order untouched), and applies the
  optional 「模拟器窗口最小化启动」. Otherwise the emulator window
  behaves like any normal app window; clicking an app / the
  Lawnchair tile brings it to the foreground normally. The
  「已把模拟器窗口压回 DroidNest 后面」 log line is gone.

v0.7.4 changes:

- **Settings controls are white cards now, not gray slabs.** Root
  cause: egui's `weak_bg_fill` (what Button/ComboBox/DragValue
  actually paint with) was never overridden, so dropdowns and value
  fields used egui's default gray. All widget visuals now inherit
  the CDS card language: white surface fill in 暖阳 / CDS dark
  surface in 深夜， hairline border, radius 14, no expansion, hover
  deepens fill + border. Combo popup is a white card (radius 16,
  soft shadow), search boxes got comfortable padding.
- **No black frame around the window.** Three causes fixed: panel
  frames no longer stroke the full window edge (dividers are single
  hairlines), eframe's near-black default clear color is replaced
  with the theme surface, and the DWM border/caption color is set
  to the theme surface (`DwmSetWindowAttribute`) in both themes.
- **Emulator window: continuous enforcement.** 0.7.3's one
  counter-raise fired (his log proved it) but the emulator
  re-raised itself and stayed pinned half off-screen. Now:
  matching is title-or-process-name in any directory (every
  candidate logged with title/pid/full exe path); WS_EX_TOPMOST is
  cleared every 300ms sweep and verified by reading the ex-style
  back (result logged); during boot + 15s after ready + 8s after
  an app launch the window is demoted behind DroidNest on every
  sweep where it sits above us or holds the foreground; position
  is clamped fully into the work area every sweep. Outside the
  grace period a deliberate click on the emulator is never fought.
  Every enforcement action is timestamped in the log panel.
  New escape hatch in 设置 → 运行时与环境： 「模拟器窗口最小化启动」
  (default off) — emulator starts minimized, clicking an app or
  the desktop tile restores it.
- **App list shows everything, with real names.** Launchable apps
  are queried via MAIN/LAUNCHER activities, so system apps (Chrome,
  Play Store, Settings, Gmail…) show up alongside installed ones,
  while input methods/services with no launcher entry (Pinyin IME)
  don't become tiles. Real labels come from one
  `dumpsys package packages` dump (zh-CN preferred), cached in
  `%APPDATA%\DroidNest\app-labels.json`; log line is now
  「共 N 个应用（含系统应用）」. Tiles are bigger Claude cards with a
  real app icon extracted from the APK on-device (toybox unzip,
  no aapt2, no pulling huge base.apks), cached in
  `%APPDATA%\DroidNest\icon-cache`; soft-tinted serif-initial
  placeholder only while extraction runs / as last fallback. The
  pinned first tile is the real default launcher by its real name
  and icon (Lawnchair / Pixel Launcher), detected via the HOME
  intent — never a generic 「桌面」 tile, and not duplicated in
  the grid. No Windows desktop/Start
  shortcuts are created — Android apps only launch from inside
  DroidNest (confirmed: no shortcut code exists in the Rust build).
- **acore crash loop auto-fix.** If logcat shows repeated
  `android.process.acore` crashes after boot, DroidNest clears only
  the system contacts provider (then telephony if it still loops),
  logs 「检测到联系人进程崩溃，已自动修复」, once per boot. No user
  app data is touched; clean boots do nothing.

## What works (v0.7.3)

v0.7.3 changes:

- **Window icon fixed.** The taskbar button and title bar showed
  eframe's default "e" icon because the viewport icon was never set
  (the exe's embedded resource icon was already the W logo). The
  window now uses the app logo (256×256 RGBA from `assets/logo.png`)
  for the taskbar, title bar, and Alt-Tab. Note: Windows caches
  icons aggressively — if the old "e" sticks around, extract to a
  fresh folder (or rename the exe) and it will pick up the W.
- **Frameless window with custom title bar.** The Windows title bar
  is gone; a 40px CDS title
  bar blends with the sidebar surface, W logo + serif wordmark on
  the left, subtle minimize/maximize/close on the right (close turns
  Windows-red on hover), drag to move, double-click to maximize,
  invisible 6px resize handles on all edges/corners. Both themes
  style it.
- **Soft rounded everywhere + settings modal.** Every card, tile,
  input, banner and dialog now uses the large composer-style radius
  (~20px, hairline border, subtle shadow, generous padding).
  Settings is a Claude-Desktop-style modal: dimmed background,
  24px-radius card, left nav column with search box and pill
  selection （运行时与环境/性能与资源/显示/实验室）, right content
  rows with label + muted description, right-aligned controls,
  hairline dividers, close X / Esc / click-outside to dismiss.
- **UI rebuilt on CDS design tokens.** 暖阳 is now the CDS light
  surface ladder (#f9f9f7 → #fcfcfb → #ffffff), 深夜 the CDS dark
  ladder (#0b0b0b → #151515 → #1a1a19 → #20201f, much darker than
  before), hairline alpha borders (5/10/20%), clay #d97757 with
  brand fill #c6613f, radius matrix (button 8 / panel 10 / card 12 /
  dialog 16 / pill 999), segmented control with sliding thumb,
  6px status dot (clay breathe/blink), button press squish 0.975,
  hover/active motion 60–200ms. Token values follow the
  MIT-licensed [open-claude-ui](https://github.com/Caho1/open-claude-ui)
  documentation of the Claude desktop design system
  (`code-examples/cds-theme.css`); values copied, no code vendored.
  Still exactly two themes （暖阳/深夜）, auto-switch by time, serif
  headings.
- **Emulator window manners, round two.** The window still jumped
  to the very front and sat half covering the top of the screen.
  Matching is now by owning process (emulator.exe /
  qemu-system-*.exe under the runtime dir, title as fallback), the
  sweep runs every 300ms, topmost is cleared with SWP_NOACTIVATE,
  one automatic foreground grab right after boot/launch is demoted
  behind the DroidNest window, and the emulator window is placed
  fully inside the monitor work area once when it first appears
  (right of the main window if it fits, else centered) — never
  moved again after that. The log panel now reports what the sweep
  sees （发现模拟器窗口 / 已取消置顶 / 位置）, so a failing match is
  visible instead of silent.

v0.7.2 changes:

- **App list fixed.** Root causes: background results never requested a
  UI repaint (the list sat unprocessed while the UI slept), and
  `pm list packages -3` ran before PackageManager was ready, returned
  "Can't find service: package", and was parsed as an empty list with
  no retry. Now every background thread requests a repaint, the query
  retries for ~16s, adb errors surface in the log panel, and 刷新应用
  really re-runs adb. A 1s heartbeat while running keeps the UI live.
- **Emulator window no longer steals topmost/focus.** A Win32 sweep
  (raw user32 FFI) clears `WS_EX_TOPMOST` on the "Android Emulator -
  droidnest" / "Extended Controls - droidnest" windows every second
  while running, and the DroidNest window is brought back to the
  foreground once boot completes. The emulator window itself stays
  visible — it is the Android screen in this version.
- **Same-folder runtime auto-deploy** (see above): `runtime.zip` next
  to the exe is unpacked (either layout: top-level `runtime\` folder
  or files at root) and compressed images expanded natively
  (statically-built liblzma for `.xz`, flate2 for `.gz`).
- **GPU software-fallback is now visible and acted on.** `-gpu host`
  can silently fall back to SwiftShader/lavapipe. After boot the real
  renderer is read via `dumpsys SurfaceFlinger` and shown in the log
  panel （实际渲染：…), along with the emulator's `emuglConfig_init`
  line. If a hardware mode (host / angle_indirect) actually landed on
  software rendering, the fallback chain moves to the next backend
  instead of silently staying laggy. A snapshot saved under a
  different GPU mode (including the first Rust run after the Electron
  build) is invalidated so it can't carry software-rendering state
  into a host boot.
- **New UI:** left sidebar （应用 / 安装 APK / 设置 / 使用手册）, app
  tile grid with 桌面 pinned first, search, glowing status pill,
  bottom status bar with collapsible log panel, settings grouped as
  运行时与环境 / 性能与资源 / 显示 / 实验室. Two themes only: 「暖阳」
  (warm cream, clay accent #D97757) and 「深夜」 (warm dark), default
  auto-switch by local time (07:00–19:00 暖阳， 19:00–07:00 深夜）,
  toggle + manual choice in 设置 → 显示， persisted in
  `rust-settings.json`. Serif display headings: embedded Cormorant
  Garamond (Latin) + Noto Serif SC subset (Chinese UI strings); body
  stays Noto Sans SC subset.

Carried over from v0.7.0/v0.7.1:

- Start/stop the Android runtime with the same emulator arguments as
  the Electron build (`-avd droidnest`, `-no-boot-anim`, crash-report
  off, zh-CN locale, fast DNS, snapshot rules), ADB auth env
  (`ADB_VENDOR_KEYS` + `ANDROID_SDK_HOME`, host key auto-generated),
  boot wait via `sys.boot_completed`, GPU fallback
  host → angle_indirect → swangle → software.
- AVD preparation: `config.ini` (Wi-Fi, camera, audio, orientation
  sensor off), ext4 userdata seed grown with the emulator's own
  qemu-img/resize2fs, image-change wipe, snapshot invalidation on
  resolution/GPU/memory change.
- App list with search, click to launch
  (`cmd package resolve-activity` + `am start`); install APK via file
  picker or drag-and-drop (`adb install -r -t`) with adb error text.
- Settings: resolution (6 presets, density scaled), GPU mode,
  max-font toggle (`font_scale 1.30` after every boot), memory/cores.
- Kill everything on exit: graceful `adb emu kill`, taskkill the
  process tree, sweep that only kills our own emulator/qemu and our
  exact bundled adb.exe. Closing during boot/stop cancels cleanly.
- Emulator output captured to `%APPDATA%\DroidNest\emulator.log`;
  failed boots show the log tail in the log panel.

Note: without per-app window embedding (below), the emulator's own
window is the Android screen — launching an app switches to it there.

## Roadmap (not in v1.1.1)

- Per-app independent windows (window embedding/attach, like the old
  Electron build). Until then apps open inside the Android desktop
  window — this is the main known limit of v1.1.1.

## Build

Rust stable (rustup). The `xz2` dependency builds liblzma from
bundled C sources, so a C compiler for the target must be on PATH.

Windows (cross-compile from Linux with mingw-w64 / llvm-mingw):

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
# -> target/x86_64-pc-windows-gnu/release/DroidNest.exe
```

Linux:

```sh
scripts/build-linux.sh
# -> dist/DroidNest-v1.1.1-linux-x86_64.tar.gz
scripts/package-deb.sh
# -> dist/DroidNest_1.1.1_amd64.deb
scripts/package-appimage.sh
# -> dist/DroidNest-1.1.1-x86_64.AppImage
```

macOS (on a Mac; see `docs-macos-build.md` for signing):

```sh
scripts/build-macos.sh
```

Tests: `cargo test` (parsers, i18n completeness, zip layout,
ext4 seed, process-ownership rules, Google repository XML).

## Layout

- `src/main.rs` — egui UI (sidebar, tiles, themes) + app state machine
- `src/platform.rs` — per-OS paths, binary names, clock, file manager
- `src/runtime.rs` — runtime discovery/deploy (incl. Google components on Linux/macOS), AVD/config.ini
- `src/emulator.rs` — emulator args/env, spawn, boot wait, GPU fallback
- `src/adb.rs` — adb wrapper (packages, launch, install, renderer, font scale)
- `src/winfix.rs` — Win32 topmost sweep (no-op elsewhere)
- `src/procutil.rs` — hidden spawn, kill tree, exit sweep (taskkill / SIGKILL, CIM / /proc / ps)
- `src/userdata.rs` — minimal ext4 seed
- `src/settings.rs` — settings + Electron settings.json reading
- `assets/` — logo, icon, subset fonts, Cormorant Garamond

Renamed from WinDroid: data dir, AVD (`droidnest`, so the
emulator window title matches) and shared folder
(`DroidNestShared`) all migrate in place on first run —
existing installs keep their Android data, settings and files.
First boot after the rename is cold (snapshot invalidated).

## License

MIT. Based on the WinDroid project (Electron build, itself a fork of
ApkStart by RoutineMiku, MIT). Not affiliated with Microsoft or Google.

Bundled third-party open-source components, under their own licenses: Lawnchair (Apache-2.0) is
downloaded from its official release on first run.
