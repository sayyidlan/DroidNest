//! Settings persistence.
//!
//! Two files are involved:
//! - `%APPDATA%\DroidNest\settings.json` — written by the Electron version;
//!   we only *read* `runtime.dir` / `runtime.avdDir` from it so an existing
//!   install's runtime and Android data are reused as-is.
//! - `%APPDATA%\DroidNest\rust-settings.json` — this Rust version's own
//!   settings, so the two builds never fight over one file.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Resolution presets: (width, height, density dpi).
/// Density scales with resolution at a constant 360dp logical width,
/// mirroring the Electron build (v0.6.16) so text stays readable.
pub const RESOLUTIONS: [(u32, u32, u32); 6] = [
    (540, 960, 240),
    (720, 1280, 320),
    (900, 1600, 400),
    (1080, 1920, 480),
    (1080, 2400, 480),
    (1440, 2560, 640),
];

/// GPU backends offered in settings, in fallback order.
pub const GPU_MODES: [&str; 4] = ["host", "angle_indirect", "swangle", "software"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Index into RESOLUTIONS. Core fields carry serde defaults
    /// matching `Settings::default`, so a partial/older file
    /// loads with sane values instead of failing the whole parse.
    #[serde(default = "default_resolution")]
    pub resolution: usize,
    /// One of GPU_MODES.
    #[serde(default = "default_gpu")]
    pub gpu: String,
    /// Apply maximum Android font scale (1.30) after boot.
    #[serde(default = "default_true")]
    pub max_font: bool,
    #[serde(default = "default_memory_mb")]
    pub memory_mb: u32,
    #[serde(default = "default_cores")]
    pub cores: u32,
    #[serde(default = "default_data_mb")]
    pub data_mb: u32,
    /// Theme auto-switch by local time (07:00-19:00 暖阳， else 深夜）.
    #[serde(default = "default_true")]
    pub theme_auto: bool,
    /// Manual theme choice when auto is off: false = 暖阳， true = 深夜.
    #[serde(default)]
    pub theme_dark: bool,
    /// Escape hatch: minimize the emulator window on boot; clicking
    /// an app / the desktop tile restores it.
    #[serde(default)]
    pub emu_minimized: bool,
    /// First-run onboarding completed (returning users skip it).
    #[serde(default)]
    pub onboarding_done: bool,
    /// UI language chosen in onboarding step 1 (default English).
    #[serde(default = "default_language")]
    pub language: String,
    /// Onboarding options, saved and applied.
    #[serde(default = "default_true")]
    pub play_store: bool,
    #[serde(default)]
    pub magisk: bool,
    #[serde(default = "default_true")]
    pub install_lawnchair: bool,
    /// Lawnchair auto-install already done once.
    #[serde(default)]
    pub lawnchair_done: bool,
    /// Custom runtime download URL; empty = official GitHub Release.
    #[serde(default)]
    pub runtime_url: String,
    /// Runtime root folder, remembered from the last successful
    /// discovery or chosen manually in Settings. Tried first on
    /// the next launch, so moving the exe no longer loses the
    /// runtime. Empty = not recorded yet.
    #[serde(default)]
    pub runtime_path: String,
    /// Active Android version (11–17; 125=12L, 161=16.1). 14 is the bundled
    /// runtime; 13 and 15 live in sibling `runtime-android13` /
    /// `runtime-android15` folders once downloaded (see
    /// android_version.rs). Kept in sync with the image
    /// discovery actually found, so it never claims a version
    /// that is not really running.
    #[serde(default = "default_android_version")]
    pub android_version: u32,
    /// Android version + runtime path active before the last
    /// version switch, recorded so a failed switch can roll
    /// back to exactly what worked. 0 / empty = no switch yet.
    #[serde(default)]
    pub android_version_prev: u32,
    #[serde(default)]
    pub runtime_path_prev: String,
    /// Last emulator window position (physical pixels, top-left)
    /// as left by the user; restored by the window sweep on the
    /// next boot, clamped into the work area. None = never seen.
    #[serde(default)]
    pub emu_window_x: Option<i32>,
    #[serde(default)]
    pub emu_window_y: Option<i32>,
    /// Check GitHub Releases for a newer DroidNest on startup.
    #[serde(default = "default_true")]
    pub auto_update: bool,
    // ---- Lab （实验室） ----
    /// Shared folder two-way sync while Android runs.
    #[serde(default = "default_true")]
    pub shared_folder: bool,
    /// Host microphone into Android (hw.audioInput).
    #[serde(default = "default_true")]
    pub mic_input: bool,
    /// Android audio out to host speakers (hw.audioOutput).
    #[serde(default = "default_true")]
    pub audio_output: bool,
    /// Virtual/emulated cameras (hw.camera.*). Legacy on/off,
    /// kept in sync with camera_mode.
    #[serde(default = "default_true")]
    pub camera: bool,
    /// Back camera source: 0 virtual scene, 1 host webcam
    /// (webcam0, the default), 2 emulated, 3 off.
    #[serde(default = "default_camera_mode")]
    pub camera_mode: usize,
    /// One-time migration: settings written before webcam became
    /// the default carry camera_mode 0 (virtual scene) without the
    /// user ever choosing it; flip those to webcam once. Choosing
    /// virtual scene in Lab afterwards sets this and sticks.
    #[serde(default)]
    pub camera_default_migrated: bool,
    /// Host Vulkan driver for apps; off = -feature -Vulkan.
    #[serde(default = "default_true")]
    pub vulkan: bool,
    /// Render quality: 0 high (skiavk), 1 balanced (skiagl),
    /// 2 performance (legacy opengl). Applied via
    /// debug.hwui.renderer after boot.
    #[serde(default = "default_quality")]
    pub render_quality: usize,
    /// Two-way clipboard sync while Android runs. Opt-in:
    /// missing from an older file means off, as in `Default`.
    #[serde(default)]
    pub clipboard_sync: bool,
    /// Forward Android notifications to host. Opt-in, as above.
    #[serde(default)]
    pub notifications: bool,
    /// Apply proxy to Android on boot / when applied in Lab.
    #[serde(default)]
    pub proxy_enabled: bool,
    #[serde(default = "default_proxy_host")]
    pub proxy_host: String,
    #[serde(default = "default_proxy_port")]
    pub proxy_port: u16,
    /// Pass host gamepads to Android (next start).
    #[serde(default = "default_true")]
    pub gamepad: bool,
    /// Last simulated location.
    #[serde(default = "default_geo_lat")]
    pub geo_lat: f64,
    #[serde(default = "default_geo_lon")]
    pub geo_lon: f64,
}

fn default_resolution() -> usize { 3 } // 1080x1920
fn default_android_version() -> u32 { 14 } // bundled runtime
fn default_gpu() -> String { "host".to_string() }
fn default_memory_mb() -> u32 { 4096 }
fn default_cores() -> u32 { 4 }
fn default_data_mb() -> u32 { 6144 }
fn default_geo_lat() -> f64 { 39.9042 }
fn default_geo_lon() -> f64 { 116.4074 }

fn default_language() -> String {
    "en".to_string()
}

fn default_true() -> bool {
    true
}

fn default_camera_mode() -> usize {
    1 // host webcam (webcam0)
}

fn default_proxy_host() -> String { "127.0.0.1".to_string() }
fn default_proxy_port() -> u16 { 7890 }
fn default_quality() -> usize {
    1
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            resolution: 3, // 1080x1920
            gpu: "host".to_string(),
            max_font: true,
            memory_mb: 4096,
            cores: 4,
            data_mb: 6144,
            theme_auto: true,
            theme_dark: false,
            emu_minimized: false,
            onboarding_done: false,
            language: default_language(),
            play_store: true,
            magisk: false,
            install_lawnchair: true,
            lawnchair_done: false,
            runtime_url: String::new(),
            runtime_path: String::new(),
            android_version: default_android_version(),
            android_version_prev: 0,
            runtime_path_prev: String::new(),
            emu_window_x: None,
            emu_window_y: None,
            auto_update: true,
            shared_folder: true,
            mic_input: true,
            audio_output: true,
            camera: true,
            camera_mode: 1,
            camera_default_migrated: true,
            vulkan: true,
            render_quality: 1,
            clipboard_sync: false,
            notifications: false,
            proxy_enabled: false,
            proxy_host: default_proxy_host(),
            proxy_port: default_proxy_port(),
            gamepad: true,
            geo_lat: 39.9042,
            geo_lon: 116.4074,
        }
    }
}

impl Settings {
    pub fn screen(&self) -> (u32, u32, u32) {
        RESOLUTIONS[self.resolution.min(RESOLUTIONS.len() - 1)]
    }

    pub fn load() -> Self {
        let path = data_dir().join("rust-settings.json");
        let mut s: Settings = match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(s) => s,
                Err(_) => {
                    // Quarantine the unparseable file instead of
                    // silently overwriting it with defaults on the
                    // next save — the user's settings stay
                    // recoverable by hand.
                    quarantine_bad(&path);
                    Settings::default()
                }
            },
            Err(_) => Settings::default(),
        };
        if !GPU_MODES.contains(&s.gpu.as_str()) {
            s.gpu = "host".to_string();
        }
        if s.resolution >= RESOLUTIONS.len() {
            s.resolution = 3;
        }
        s.memory_mb = s.memory_mb.clamp(1024, 16384);
        s.cores = s.cores.clamp(1, 16);
        s.data_mb = s.data_mb.clamp(2048, 65536);
        if s.render_quality > 2 {
            s.render_quality = 1;
        }
        if s.camera_mode > 3 {
            s.camera_mode = 1;
        }
        // Only catalog versions are valid; anything else (hand-
        // edited file, future version read by an older build)
        // falls back to the bundled Android 14.
        if ![11, 12, 125, 13, 14, 15, 16, 161, 17].contains(&s.android_version) {
            s.android_version = default_android_version();
        }
        if s.android_version_prev != 0 && ![11, 12, 125, 13, 14, 15, 16, 161, 17].contains(&s.android_version_prev) {
            s.android_version_prev = 0;
            s.runtime_path_prev.clear();
        }
        // Legacy settings with camera off and no mode recorded.
        if !s.camera && s.camera_mode == 0 {
            s.camera_mode = 3;
        }
        // Virtual scene was the old default and renders green
        // blocks without its room assets; Sayyid doesn't want it.
        // Migrate untouched old settings to the host webcam once.
        if !s.camera_default_migrated {
            if s.camera && s.camera_mode == 0 {
                s.camera_mode = 1;
            }
            s.camera_default_migrated = true;
        }
        s
    }

    pub fn save(&self) {
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(text) = serde_json::to_string_pretty(self) {
            // Atomic temp+rename: a crash/power loss mid-save
            // must not leave a truncated settings file.
            let _ = atomic_write(&dir.join("rust-settings.json"), text.as_bytes());
        }
    }
}

/// Move an unparseable settings file aside as
/// `rust-settings.json.bad` (timestamped if that already
/// exists, so an earlier quarantined file is never clobbered).
fn quarantine_bad(path: &std::path::Path) {
    let bad = PathBuf::from(format!("{}.bad", path.display()));
    let dest = if bad.exists() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        PathBuf::from(format!("{}.bad-{stamp}", path.display()))
    } else {
        bad
    };
    let _ = std::fs::rename(path, dest);
}

/// Write `bytes` to `path` atomically: hidden temp file in the
/// same directory, fsync, then rename over the destination.
/// Shared by settings save and the shared-folder sync state.
pub(crate) fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent {
        std::fs::create_dir_all(parent)?;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_name = format!(".{name}.tmp-{}-{n}", std::process::id());
    let temp = match parent {
        Some(parent) => parent.join(&temp_name),
        None => PathBuf::from(&temp_name),
    };
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// Per-user data dir — see platform::data_dir for the per-OS
/// paths (Windows %APPDATA%\DroidNest, macOS ~/Library/Application
/// Support/DroidNest, Linux ~/.config/droidnest).
pub fn data_dir() -> PathBuf {
    crate::platform::data_dir()
}

/// Read `runtime.dir` / `runtime.avdDir` from the Electron settings.json.
/// Returns (runtime_dir, avd_dir), each empty when unset.
pub fn electron_runtime_dirs() -> (String, String) {
    let path = data_dir().join("settings.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return (String::new(), String::new());
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return (String::new(), String::new());
    };
    let get = |key: &str| {
        v.get("runtime")
            .and_then(|r| r.get(key))
            .and_then(|d| d.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    (get("dir"), get("avdDir"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let s = Settings::default();
        assert_eq!(s.screen(), (1080, 1920, 480));
        assert!(GPU_MODES.contains(&s.gpu.as_str()));
        assert!(s.max_font);
        assert!(!s.emu_minimized);
        assert_eq!(s.camera_mode, 1); // host webcam by default
    }

    #[test]
    fn partial_json_uses_core_defaults_and_opt_ins_off() {
        // Older/partial file: core fields default instead of the
        // whole parse failing, and clipboard/notifications stay
        // off unless explicitly enabled.
        let s: Settings = serde_json::from_str(r#"{"language":"de"}"#).unwrap();
        assert_eq!(s.language, "de");
        assert_eq!(s.resolution, 3);
        assert_eq!(s.gpu, "host");
        assert!(s.max_font);
        assert_eq!(s.memory_mb, 4096);
        assert_eq!(s.cores, 4);
        assert_eq!(s.data_mb, 6144);
        assert!(!s.clipboard_sync);
        assert!(!s.notifications);
        assert_eq!(s.android_version, 14); // bundled by default
        assert_eq!(s.android_version_prev, 0);
        assert!(s.runtime_path_prev.is_empty());
        let s: Settings =
            serde_json::from_str(r#"{"clipboard_sync":true,"notifications":true}"#).unwrap();
        assert!(s.clipboard_sync && s.notifications);
    }

    #[test]
    fn atomic_write_and_quarantine() {
        let dir = std::env::temp_dir().join(format!("droidnest-settings-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rust-settings.json");
        atomic_write(&path, b"{not json").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{not json");
        atomic_write(&path, b"{}").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{}");
        quarantine_bad(&path);
        assert!(!path.exists());
        assert_eq!(
            std::fs::read(dir.join("rust-settings.json.bad")).unwrap(),
            b"{}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
