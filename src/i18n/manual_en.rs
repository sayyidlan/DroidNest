//! Manual (English) — detailed, matching current features.

pub static MANUAL: &[(&str, &str)] = &[
    (
        "1. DroidNest in 30 seconds",
        "DroidNest is an Android subsystem for Windows, Linux and macOS: a full Android 14 runs in the emulator, with Play Store built in and root available. \
         Apps live and open inside DroidNest only — no pile of shortcuts on your desktop, unlike old-school emulators.\n\n\
         You only do three things: 1) prepare the runtime package once (download or place it manually, see section 2); \
         2) press Start Android and wait for the status to turn ready; 3) click an app to open it, or drop an APK to install. \
         Closing the DroidNest window stops the emulator and cleans up every related process — nothing left running, no manual killing.",
    ),
    (
        "2. Install and first launch",
        "DroidNest itself is a single executable (a few MB). The real workhorse is the runtime package (about 1.35 GB: emulator + Android 14 system image). Prepare it one of two ways:\n\n\
         Option A (recommended): on first launch, pick your language, then press Download runtime on the Android runtime step. \
         The download is resumable — close it mid-way and it continues where it stopped. When done it verifies integrity, unpacks and expands the system image by itself.\n\n\
         Option B: put runtime.zip, or an unpacked runtime folder, next to the DroidNest executable and press Check again. \
         The runtime folder is remembered once found, so moving the executable later never loses it; you can also choose it yourself in Settings → Runtime & environment → Runtime location. \
         Coming from the old DroidNest? Nothing to prepare: the old runtime and Android data are found and reused automatically, installed apps carry over.\n\n\
         First setup takes a few minutes (unpacking + expanding a 3 GB system image). That is a one-time cost; later boots take under a minute.\n\n\
         Linux / macOS: the Windows runtime package cannot run there (different emulator binaries), so the in-app download fetches Google's official emulator, platform-tools and system image for your machine instead (about 1.9 GB) and assembles the same runtime folder. Linux needs KVM: you must have read/write access to /dev/kvm (usually: sudo usermod -aG kvm $USER, then log in again). Apple Silicon Macs run the arm64 image, Intel Macs and Linux PCs the x86_64 image. Settings and Android data live in ~/.config/droidnest (Linux) or ~/Library/Application Support/DroidNest (macOS).",
    ),
    (
        "3. Everyday use",
        "Start: press Start Android, or just click any app (Android boots first, then the app opens). Once the status says Runtime ready, \
         the Apps page lists everything — including system apps (Chrome, Play Store, Settings) with real names and real icons. \
         The first tile is the default launcher, Lawnchair (open source); click it for the Android home screen.\n\n\
         Install apps: drop an APK file anywhere on the DroidNest window, or use Choose APK file on the Install APK page. \
         Android boots automatically if needed, and the app list refreshes after installing.\n\n\
         Stop: press Stop, or close the DroidNest window. Emulator, QEMU and adb processes are all cleaned up.\n\n\
         Search: the search box on the Apps page filters by name or package.\n\n\
         Typing: use your computer keyboard directly in the Android window, or tap the on-screen keyboard (the stock Google Pinyin / Gboard).",
    ),
    (
        "4. The runtime package: download, verify, repair",
        "Why the download takes a while: the package is about 1.35 GB from GitHub. The UI shows percent and speed. \
         If the network drops, the partial download is kept and the next attempt resumes instead of restarting.\n\n\
         Verification: after downloading, DroidNest checks every part against the official size and SHA-256. \
         A part that fails is never unpacked — you are asked to download again. After unpacking it also checks the system image expanded completely before calling the runtime ready. No half-installed boot errors.\n\n\
         Custom URL: Settings → Runtime & environment → Runtime download URL. Empty means the official GitHub Release; a direct runtime.zip link works too.\n\n\
         Repair: if the runtime is damaged or setup was interrupted, the next launch detects it and offers re-download / re-check instead of crash-looping. Manual repair: delete the runtime folder next to the exe and download again.",
    ),
    (
        "5. Settings guide",
        "Settings has four groups; the search box at the top finds options by keyword:\n\n\
         Runtime & environment: runtime status and location, check again, download runtime, download URL; Start emulator minimized keeps the Android window tucked away until you click an app.\n\n\
         Performance & resources: GPU rendering (host is fastest; black picture → swangle/software), memory, CPU cores. Changes apply after restarting Android. 4 GB memory is a good start; give 8 GB if your PC has plenty.\n\n\
         Display: resolution (density scales automatically, text stays readable), maximum font, theme (Warm Sun / Deep Night / Auto), interface language, run setup again.\n\n\
         Lab: experimental features like Magisk one-click root and shared folder, arriving in later versions.",
    ),
    (
        "6. Themes and languages",
        "Two themes only: Warm Sun (light) and Deep Night (dark). By default they switch with your clock (07:00–19:00 Warm Sun, otherwise Deep Night); \
         turn auto off in Settings → Display to choose manually.\n\n\
         16 interface languages: English, 中文， Deutsch, Español, Français, Português, Русский, Italiano, ئۇيغۇرچە, বাংলা, हिन्दी, \
         Bahasa Melayu, Қазақша, قازاقشا, العربية, Azərbaycan dili. Pick one in setup step 1, or change anytime in Settings → Display → Language; it applies immediately. \
         Arabic, Uyghur and Kazakh (Arabic script) are right-to-left: the whole layout mirrors — sidebar on the right, text right-aligned.",
    ),
    (
        "7. Picture and performance",
        "Smoothness depends on GPU rendering using host (your real graphics card). If the log's actual-renderer line names your GPU (e.g. RTX 4060), you are good; \
         SwiftShader/lavapipe means CPU software rendering and it will feel laggy — DroidNest retries other backends automatically, and you can also switch GPU rendering manually in Settings.\n\n\
         Higher resolution costs more GPU. 1080×1920 is the default; 720×1280 still looks sharp and runs smoother on weaker PCs. \
         Text too small? Turn on Maximum font — Android font size goes to maximum on every boot.\n\n\
         Slow boots: check hardware acceleration. Intel VT-x / AMD SVM must be on in BIOS, and Windows Hypervisor Platform enabled in Windows Features (restart after changing). Without acceleration it still runs, just several times slower.",
    ),
    (
        "8. Troubleshooting: apps that won't install",
        "The log names the failure reason; match it here:\n\n\
         INSTALL_FAILED_NO_MATCHING_ABIS: the app ships ARM libraries only. The image includes ARM translation, so 64-bit ARM apps usually install; pure 32-bit ARM apps cannot — find a 64-bit build.\n\n\
         INSTALL_FAILED_UPDATE_INCOMPATIBLE / signature mismatch: uninstall the old version inside Android first.\n\n\
         INSTALL_FAILED_VERSION_DOWNGRADE: a newer version is installed; uninstall before downgrading.\n\n\
         INSTALL_FAILED_INSUFFICIENT_STORAGE: Android is out of space — remove apps or free disk space.\n\n\
         INSTALL_PARSE_FAILED_NO_CERTIFICATES / INVALID_APK: the APK is damaged or incomplete — get a fresh copy.\n\n\
         Installs fine but crashes on launch: usually a 32-bit ARM app (old WeChat builds) that cannot load 32-bit libraries on the 64-bit image — install the 64-bit APK. \
         A few apps detect emulators and refuse to run anywhere; that is a limitation, not a bug.",
    ),
    (
        "9. Troubleshooting: boot and connection",
        "Stuck on Starting: first boot expands the image and initializes data, a few minutes is normal. Over ten minutes, open the log, read the last lines, and send them to the author.\n\n\
         adb shows offline / unauthorized: usually stale authorization state from an old snapshot. DroidNest prepares authorization before boot, so the Allow USB debugging dialog never appears in the emulator — do not go looking for it. \
         Persistent offline: stop the runtime and start again; last resort, delete %APPDATA%\\DroidNest\\avd for fresh Android data (apps need reinstalling).\n\n\
         Emulator already running / same AVD: an old process did not exit. Close DroidNest, wait a few seconds, reopen; or end emulator.exe, qemu-system-x86_64.exe and adb.exe in Task Manager. Never run the old DroidNest at the same time — both share one Android data set and will fight.\n\n\
         Window off-screen or always on top: DroidNest pulls the emulator window back on-screen and clears topmost automatically. To keep it hidden at boot, enable Start emulator minimized in Settings.",
    ),
    (
        "10. Troubleshooting: picture, sound, camera",
        "Black or garbled picture: Settings → Performance & resources → GPU rendering, try swangle then software, restart Android. Very old GPU drivers cause this too — update from the vendor site.\n\n\
         No sound: check the Windows output device is not muted and Android media volume is not zero. Audio works both ways (speaker + microphone); if an app records silence, check its microphone permission inside Android.\n\n\
         Camera: your PC webcam (webcam0) by default, set in Lab. If no webcam is found it falls back to an emulated camera. Virtual scene is still available in Lab but needs its room assets.\n\n\
         Contacts process error (android.process.acore keeps stopping): DroidNest detects and repairs this automatically after boot; no manual data clearing needed.",
    ),
    (
        "11. Data and folders",
        "Android data (installed apps, accounts, files) lives in %APPDATA%\\DroidNest\\avd, settings in rust-settings.json beside it, \
         and the raw emulator log in %APPDATA%\\DroidNest\\emulator.log. The runtime sits in the runtime folder next to DroidNest.exe.\n\n\
         Backup: copy the avd folder and you have backed up all Android data. Moving PCs: copy DroidNest.exe, the runtime folder and the avd folder together.\n\n\
         Uninstall: delete DroidNest.exe and the runtime folder; delete %APPDATA%\\DroidNest to remove Android data too. No registry leftovers, no background service.",
    ),
    (
        "12. Getting help",
        "Logs make reports useful: open Log at the bottom right and screenshot it, or send %APPDATA%\\DroidNest\\emulator.log. \
         Say three things: what you clicked, what you saw, what you expected.\n\n\
         Channels: the website windroid.us.ci, GitHub Issues on sayyidlan/WinDroid, and the Discord community (link in the website footer). \
         DroidNest is open source, free and ad-free, maintained in the author's spare time — replies may take a while.",
    ),
    (
        "13. Magisk root: automatic, and the manual fallback",
        "Automatic (normal case): start Android, open Settings → Lab, turn on Magisk root and tap Patch with Magisk once. DroidNest downloads the official Magisk app, installs it, and patches the ramdisk by itself — no steps inside the Magisk app. When the log says the patched ramdisk is saved, restart Android: root is on, and the log confirms the Magisk version. The Lab switch then turns root on and off; off boots the stock ramdisk.\n\nIf the automatic patch fails: DroidNest switches to the manual fallback by itself and opens Magisk. It has already placed two files in Android's Download folder: /sdcard/Download/boot.img and /sdcard/Download/ramdisk.img. In Magisk tap Install → Select and patch a file → choose boot.img → Start. Do NOT choose ramdisk.img: the emulator ramdisk is a raw compressed archive, not a boot image, and Magisk rejects it with Unable to unpack boot image. boot.img is the same ramdisk wrapped as a boot image so Magisk can patch it. When Magisk finishes, DroidNest picks up magisk_patched-*.img from Download by itself, extracts the patched ramdisk and saves it — just restart Android.\n\nStill failing? Read the last log lines: no network means the Magisk download failed (retry when online); Android not running means start Android first and tap Patch again. Nothing here can brick the boot: a bad patch is rejected before saving, and turning the switch off always boots stock.\n\nNote: if Magisk prompts you to reboot, do not reboot inside Android. Go back to the DroidNest window and manually stop Android, then start it again — that is the restart that makes root take effect.",
    ),
];
