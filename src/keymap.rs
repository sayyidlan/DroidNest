//! BlueStacks-style key mapping: physical keyboard keys tap
//! points on the Android screen, with one profile per app
//! package (plus a `*` fallback profile).
//!
//! How it works, honestly:
//! - Profiles live in `keymaps.json` in the app data dir. A
//!   mapping is key -> normalized (x, y) in 0..=1, so it survives
//!   resolution changes; coordinates scale to the device's real
//!   size (`wm size`, falling back to the settings resolution)
//!   at tap time.
//! - Capture is Windows-only: a background thread polls
//!   `GetAsyncKeyState` for the mapped keys, but only fires
//!   while the emulator window itself is the foreground
//!   window (matched by its "Android Emulator" title)
//!   (so typing in DroidNest or another app never taps). No
//!   global hook is installed and keys are never swallowed —
//!   the emulator still receives the keypress too. Linux
//!   (Wayland forbids global key snooping; X11 would need an
//!   XRecord/XInput2 client we don't ship) and macOS (needs an
//!   accessibility-permission event tap) get the editor and
//!   saved profiles, but no capture yet; the UI says so.
//! - A press sends `adb shell input tap x y`. "Hold" mappings
//!   send `input swipe x y x y 600` (a fixed 0.6s long-press):
//!   a true press-until-release would need a cancellable
//!   device-side touch stream, which `input` cannot do.
//! - The active profile follows the Android foreground app,
//!   polled via `dumpsys activity` every ~1.5s; the `*`
//!   profile applies when the foreground app has none (or the
//!   foreground app can't be read). adb tap latency (~50-200ms)
//!   is inherent; taps queue on one worker thread and excess
//!   presses are dropped rather than piling up.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Long-press duration for hold mappings.
#[cfg_attr(not(windows), allow(dead_code))]
pub const HOLD_MS: u32 = 600;
/// Wildcard package: profile for every app without its own.
pub const ALL_APPS: &str = "*";
const MAX_PROFILES: usize = 64;
const MAX_MAPPINGS: usize = 128;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mapping {
    /// Canonical key name, see `parse_key` ("W", "Space", "F1"…).
    pub key: String,
    /// Normalized tap position, 0..=1 across the Android screen.
    pub x: f32,
    pub y: f32,
    /// Long-press (0.6s swipe in place) instead of a tap.
    #[serde(default)]
    pub hold: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Mapping {
    pub fn new(key: &str, x: f32, y: f32) -> Self {
        Mapping {
            key: key.to_string(),
            x: x.clamp(0.0, 1.0),
            y: y.clamp(0.0, 1.0),
            hold: false,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Android package id, or `*` for the all-apps fallback.
    pub package: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub mappings: Vec<Mapping>,
}

impl Profile {
    pub fn new(package: &str) -> Self {
        Profile {
            package: package.to_string(),
            enabled: true,
            mappings: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeymapStore {
    #[serde(default = "default_version")]
    pub version: u32,
    /// Master switch; profiles/mappings have their own toggles.
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub profiles: Vec<Profile>,
}

fn default_version() -> u32 {
    1
}

impl Default for KeymapStore {
    fn default() -> Self {
        KeymapStore {
            version: 1,
            enabled: true,
            profiles: Vec::new(),
        }
    }
}

pub fn store_path() -> PathBuf {
    crate::settings::data_dir().join("keymaps.json")
}

/// A package id we accept for a profile: `*`, or dotted
/// identifier segments (com.example.game). Deliberately strict —
/// the value ends up compared against dumpsys output, never in
/// a shell command, but a typo'd profile should fail loudly in
/// the editor instead of silently never matching.
pub fn valid_package(package: &str) -> bool {
    let package = package.trim();
    if package == ALL_APPS {
        return true;
    }
    let mut segments = package.split('.');
    let Some(first) = segments.next() else {
        return false;
    };
    if first.is_empty()
        || !first.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        || !first.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return false;
    }
    let mut count = 1;
    for seg in segments {
        count += 1;
        if seg.is_empty() || !seg.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return false;
        }
    }
    count >= 2
}

impl KeymapStore {
    pub fn load() -> Self {
        Self::load_from(&store_path())
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        let mut store: KeymapStore = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        store.sanitize();
        store
    }

    pub fn save(&self) {
        let _ = self.save_to(&store_path());
    }

    pub fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        crate::settings::atomic_write(path, text.as_bytes())
    }

    /// Normalize anything that came from disk (or a hand edit):
    /// canonical keys, clamped coordinates, one mapping per key
    /// per profile (last wins), one profile per package (first
    /// wins), sane caps. Invalid entries are dropped, never
    /// panicked on.
    pub fn sanitize(&mut self) {
        self.version = 1;
        let mut seen_packages: Vec<String> = Vec::new();
        self.profiles.retain(|p| {
            let pkg = p.package.trim().to_string();
            if !valid_package(&pkg) || seen_packages.contains(&pkg) {
                return false;
            }
            seen_packages.push(pkg);
            true
        });
        self.profiles.truncate(MAX_PROFILES);
        for profile in &mut self.profiles {
            profile.package = profile.package.trim().to_string();
            let mut cleaned: Vec<Mapping> = Vec::new();
            for m in profile.mappings.drain(..) {
                let Some(key) = parse_key(&m.key) else {
                    continue;
                };
                let mut m = m;
                m.key = key.to_string();
                m.x = if m.x.is_finite() { m.x.clamp(0.0, 1.0) } else { 0.5 };
                m.y = if m.y.is_finite() { m.y.clamp(0.0, 1.0) } else { 0.5 };
                if let Some(existing) = cleaned.iter_mut().find(|e| e.key == m.key) {
                    *existing = m;
                } else {
                    cleaned.push(m);
                }
            }
            cleaned.truncate(MAX_MAPPINGS);
            profile.mappings = cleaned;
        }
    }

    /// The profile that applies to `package`: its own enabled
    /// profile, else the enabled `*` fallback, else None.
    /// `None` package (foreground unreadable) uses the fallback.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn profile_for(&self, package: Option<&str>) -> Option<&Profile> {
        if let Some(pkg) = package {
            if let Some(p) = self
                .profiles
                .iter()
                .find(|p| p.enabled && p.package == pkg)
            {
                return Some(p);
            }
        }
        self.profiles
            .iter()
            .find(|p| p.enabled && p.package == ALL_APPS)
    }

    /// Index of the profile for `package`, creating it if the
    /// package is valid and absent. None = invalid/full.
    pub fn ensure_profile(&mut self, package: &str) -> Option<usize> {
        let package = package.trim();
        if !valid_package(package) {
            return None;
        }
        if let Some(i) = self.profiles.iter().position(|p| p.package == package) {
            return Some(i);
        }
        if self.profiles.len() >= MAX_PROFILES {
            return None;
        }
        self.profiles.push(Profile::new(package));
        Some(self.profiles.len() - 1)
    }
}

/// Normalized (0..=1) -> device pixels, rounded and clamped
/// inside the screen (x=1.0 is the last column, not past it).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn scale(x: f32, y: f32, width: u32, height: u32) -> (i32, i32) {
    let px = |v: f32, size: u32| -> i32 {
        if size == 0 {
            return 0;
        }
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
        ((v * (size - 1) as f32).round() as i32).clamp(0, size as i32 - 1)
    };
    (px(x, width), px(y, height))
}

/// `adb shell` argument list for one mapping at a device size.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn input_args(mapping: &Mapping, width: u32, height: u32) -> Vec<String> {
    let (x, y) = scale(mapping.x, mapping.y, width, height);
    if mapping.hold {
        vec![
            "input".into(),
            "swipe".into(),
            x.to_string(),
            y.to_string(),
            x.to_string(),
            y.to_string(),
            HOLD_MS.to_string(),
        ]
    } else {
        vec!["input".into(), "tap".into(), x.to_string(), y.to_string()]
    }
}

/// Parse `wm size` output; an override size (what taps actually
/// land on) beats the physical size.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_wm_size(text: &str) -> Option<(u32, u32)> {
    let mut physical = None;
    for line in text.lines() {
        let line = line.trim();
        let (is_override, rest) = if let Some(r) = line.strip_prefix("Override size:") {
            (true, r)
        } else if let Some(r) = line.strip_prefix("Physical size:") {
            (false, r)
        } else {
            continue;
        };
        let mut parts = rest.trim().split(['x', 'X']);
        let (Some(w), Some(h)) = (parts.next(), parts.next()) else {
            continue;
        };
        if let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>()) {
            if w > 0 && h > 0 {
                if is_override {
                    return Some((w, h));
                }
                physical = Some((w, h));
            }
        }
    }
    physical
}

/// Foreground package from `dumpsys activity activities` /
/// `dumpsys window windows` output (resumed activity or current
/// focus line). Takes the package before the `/` of the first
/// component on a recognized line.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_foreground_package(text: &str) -> Option<String> {
    for line in text.lines() {
        if !(line.contains("mResumedActivity")
            || line.contains("topResumedActivity")
            || line.contains("mCurrentFocus")
            || line.contains("mFocusedApp"))
        {
            continue;
        }
        let Some(slash) = line.find('/') else { continue };
        let before = &line[..slash];
        let pkg: String = before
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if valid_package(&pkg) && pkg != ALL_APPS {
            return Some(pkg);
        }
    }
    None
}

// ---------- Keys ----------

/// Every canonical key name the editor offers / capture can
/// produce. Letters/digits first (the game keys), then the rest.
pub const ALL_KEYS: &[&str] = &[
    "W", "A", "S", "D", "Q", "E", "R", "F", "G", "Z", "X", "C", "V", "B", "T", "Y", "U", "I",
    "O", "P", "H", "J", "K", "L", "N", "M", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0",
    "Space", "Shift", "Control", "Alt", "Tab", "Enter", "Escape", "Backspace", "Delete",
    "Insert", "Home", "End", "PageUp", "PageDown", "ArrowUp", "ArrowDown", "ArrowLeft",
    "ArrowRight", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    "Minus", "Equals", "Comma", "Period", "Slash", "Backslash", "Semicolon", "Quote",
    "OpenBracket", "CloseBracket", "Backtick", "Numpad0", "Numpad1", "Numpad2", "Numpad3",
    "Numpad4", "Numpad5", "Numpad6", "Numpad7", "Numpad8", "Numpad9",
];

/// Parse a key name (any case, common aliases, single
/// characters) into its canonical name. None = not a key we map.
pub fn parse_key(name: &str) -> Option<&'static str> {
    let raw = name.trim();
    if raw.is_empty() {
        return None;
    }
    // Single characters: letters, digits, punctuation.
    let mut chars = raw.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return match c {
            'a'..='z' | 'A'..='Z' => ALL_KEYS
                .iter()
                .find(|k| k.len() == 1 && k.eq_ignore_ascii_case(raw))
                .copied(),
            '0'..='9' => ALL_KEYS.iter().find(|k| **k == raw).copied(),
            '-' => Some("Minus"),
            '=' | '+' => Some("Equals"),
            ',' => Some("Comma"),
            '.' => Some("Period"),
            '/' => Some("Slash"),
            '\\' => Some("Backslash"),
            ';' => Some("Semicolon"),
            '\'' => Some("Quote"),
            '[' => Some("OpenBracket"),
            ']' => Some("CloseBracket"),
            '`' => Some("Backtick"),
            ' ' => Some("Space"),
            _ => None,
        };
    }
    let lower = raw.to_ascii_lowercase();
    let alias = match lower.as_str() {
        "esc" => "Escape",
        "spacebar" => "Space",
        "return" => "Enter",
        "ctrl" => "Control",
        "del" => "Delete",
        "ins" => "Insert",
        "pgup" => "PageUp",
        "pgdn" | "pgdown" => "PageDown",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "equal" => "Equals",
        "grave" => "Backtick",
        _ => "",
    };
    if !alias.is_empty() {
        return Some(alias);
    }
    ALL_KEYS
        .iter()
        .find(|k| k.eq_ignore_ascii_case(raw))
        .copied()
}

/// Windows virtual-key code for a canonical key name.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn vk_code(key: &str) -> Option<i32> {
    let key = parse_key(key)?;
    let code = match key {
        "Space" => 0x20,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "ArrowLeft" => 0x25,
        "ArrowUp" => 0x26,
        "ArrowRight" => 0x27,
        "ArrowDown" => 0x28,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "Backspace" => 0x08,
        "Tab" => 0x09,
        "Enter" => 0x0D,
        "Shift" => 0x10,
        "Control" => 0x11,
        "Alt" => 0x12,
        "Escape" => 0x1B,
        "Semicolon" => 0xBA,
        "Equals" => 0xBB,
        "Comma" => 0xBC,
        "Minus" => 0xBD,
        "Period" => 0xBE,
        "Slash" => 0xBF,
        "Backtick" => 0xC0,
        "OpenBracket" => 0xDB,
        "Backslash" => 0xDC,
        "CloseBracket" => 0xDD,
        "Quote" => 0xDE,
        _ => {
            if key.len() == 1 {
                // Letters A-Z and digits 0-9 are their own VKs.
                key.as_bytes()[0] as i32
            } else if let Some(n) = key.strip_prefix("Numpad") {
                0x60 + n.parse::<i32>().ok()?
            } else if let Some(n) = key.strip_prefix('F') {
                0x70 + n.parse::<i32>().ok()? - 1
            } else {
                return None;
            }
        }
    };
    Some(code)
}

/// Canonical name for an egui key (editor press-to-capture).
/// egui reports main-row and numpad digits as one key, so
/// capture always yields the main-row digit; numpad keys are
/// pickable from the dropdown instead.
pub fn from_egui_key(key: egui::Key) -> Option<&'static str> {
    use egui::Key as K;
    let name = match key {
        K::ArrowUp => "ArrowUp",
        K::ArrowDown => "ArrowDown",
        K::ArrowLeft => "ArrowLeft",
        K::ArrowRight => "ArrowRight",
        K::Escape => "Escape",
        K::Tab => "Tab",
        K::Backspace => "Backspace",
        K::Enter => "Enter",
        K::Space => "Space",
        K::Insert => "Insert",
        K::Delete => "Delete",
        K::Home => "Home",
        K::End => "End",
        K::PageUp => "PageUp",
        K::PageDown => "PageDown",
        K::Comma => "Comma",
        K::Backslash => "Backslash",
        K::Slash => "Slash",
        K::OpenBracket => "OpenBracket",
        K::CloseBracket => "CloseBracket",
        K::Backtick => "Backtick",
        K::Minus => "Minus",
        K::Period => "Period",
        K::Plus | K::Equals => "Equals",
        K::Semicolon | K::Colon => "Semicolon",
        K::Quote => "Quote",
        K::Num0 => "0",
        K::Num1 => "1",
        K::Num2 => "2",
        K::Num3 => "3",
        K::Num4 => "4",
        K::Num5 => "5",
        K::Num6 => "6",
        K::Num7 => "7",
        K::Num8 => "8",
        K::Num9 => "9",
        K::F1 => "F1",
        K::F2 => "F2",
        K::F3 => "F3",
        K::F4 => "F4",
        K::F5 => "F5",
        K::F6 => "F6",
        K::F7 => "F7",
        K::F8 => "F8",
        K::F9 => "F9",
        K::F10 => "F10",
        K::F11 => "F11",
        K::F12 => "F12",
        _ => {
            // Letters: egui's name() is the single letter.
            let name = key.name();
            return parse_key(name).filter(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_alphabetic());
        }
    };
    Some(name)
}

/// Whether key capture can work on this OS (Windows polling).
pub fn capture_supported() -> bool {
    cfg!(windows)
}

// ---------- Capture engine ----------

/// Running capture loop; dropping or stopping it ends polling.
pub struct Engine {
    stop: Arc<AtomicBool>,
}

impl Engine {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Start polling mapped keys and tapping via adb. Returns None
/// where capture is unsupported (non-Windows). `fallback_size`
/// is the settings resolution, used until `wm size` answers.
/// The store is shared with the editor: edits apply live.
pub fn spawn_engine(
    rt: crate::runtime::Runtime,
    store: Arc<Mutex<KeymapStore>>,
    fallback_size: (u32, u32),
    log: impl Fn(String) + Send + Sync + 'static,
) -> Option<Engine> {
    #[cfg(windows)]
    {
        Some(win::spawn(rt, store, fallback_size, Arc::new(log)))
    }
    #[cfg(not(windows))]
    {
        let _ = (rt, store, fallback_size, log);
        None
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use crate::adb::Adb;
    use std::collections::HashMap;
    use std::time::Duration;

    type Hwnd = *mut core::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(vk: i32) -> i16;
        fn GetForegroundWindow() -> Hwnd;
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetWindowTextW(hwnd: Hwnd, buf: *mut u16, max: i32) -> i32;
    }

    /// Is the foreground window the emulator's? Matched by
    /// window title ("Android Emulator - droidnest:5554", the
    /// same signal winfix's sweep uses). Title-only on purpose:
    /// redeclaring the process-query APIs for an image-name
    /// check clashes with winfix/procutil's signatures.
    fn foreground_is_emulator(cache: &mut (usize, bool)) -> bool {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return false;
            }
            if cache.0 == hwnd as usize {
                return cache.1;
            }
            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            let title = if len > 0 {
                String::from_utf16_lossy(&buf[..len as usize]).to_lowercase()
            } else {
                String::new()
            };
            let is_emu = title.contains("android emulator");
            *cache = (hwnd as usize, is_emu);
            is_emu
        }
    }

    struct Shared {
        package: Option<String>,
        size: (u32, u32),
    }

    pub fn spawn(
        rt: crate::runtime::Runtime,
        store: Arc<Mutex<KeymapStore>>,
        fallback_size: (u32, u32),
        log: Arc<dyn Fn(String) + Send + Sync>,
    ) -> Engine {
        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(Shared {
            package: None,
            size: fallback_size,
        }));

        // Tap worker: adb calls are slow (50-200ms); serialize
        // them off the poll loop, drop presses when backed up.
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<String>>(16);
        {
            let rt = rt.clone();
            let log = log.clone();
            std::thread::spawn(move || {
                let adb = Adb::new(&rt);
                let mut error_logged = false;
                while let Ok(args) = rx.recv() {
                    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                    match adb.shell(&refs, Duration::from_secs(5)) {
                        Ok(_) => error_logged = false,
                        Err(e) => {
                            if !error_logged {
                                error_logged = true;
                                log(crate::i18n::log_fill(
                                    &crate::i18n::keymap_log().log_failed,
                                    "error",
                                    &e,
                                ));
                            }
                        }
                    }
                }
            });
        }

        // Foreground app + device size refresher (adb-bound, so
        // never on the poll loop).
        {
            let rt = rt.clone();
            let stop = stop.clone();
            let shared = shared.clone();
            let store = store.clone();
            std::thread::spawn(move || {
                let adb = Adb::new(&rt);
                let mut tick = 0u64;
                while !stop.load(Ordering::SeqCst) {
                    // Idle (no adb traffic) while mapping is off
                    // or nothing is mapped yet.
                    let active = store.lock().map(|s| {
                        s.enabled
                            && s.profiles.iter().any(|p| {
                                p.enabled && p.mappings.iter().any(|m| m.enabled)
                            })
                    }).unwrap_or(false);
                    if !active {
                        std::thread::sleep(Duration::from_millis(500));
                        continue;
                    }
                    // Device-side grep keeps the dump small.
                    let pkg = adb
                        .shell(
                            &["dumpsys activity activities | grep -E 'mResumedActivity|topResumedActivity'"],
                            Duration::from_secs(5),
                        )
                        .ok()
                        .and_then(|t| parse_foreground_package(&t))
                        .or_else(|| {
                            adb.shell(
                                &["dumpsys window windows | grep -E 'mCurrentFocus|mFocusedApp'"],
                                Duration::from_secs(5),
                            )
                            .ok()
                            .and_then(|t| parse_foreground_package(&t))
                        });
                    if let Ok(mut s) = shared.lock() {
                        if pkg.is_some() {
                            s.package = pkg;
                        }
                    }
                    if tick % 8 == 0 {
                        if let Ok(text) = adb.shell(&["wm", "size"], Duration::from_secs(5)) {
                            if let Some(size) = parse_wm_size(&text) {
                                if let Ok(mut s) = shared.lock() {
                                    s.size = size;
                                }
                            }
                        }
                    }
                    tick += 1;
                    for _ in 0..15 {
                        if stop.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            });
        }

        // Poll loop: edge-detect mapped keys, fire only while
        // the emulator window is foreground. Key state is tracked
        // even while unfocused, so holding a key through an
        // alt-tab doesn't fire on focus.
        {
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut prev: HashMap<String, bool> = HashMap::new();
                let mut fg_cache: (usize, bool) = (0, false);
                while !stop.load(Ordering::SeqCst) {
                    let mappings: Vec<Mapping> = {
                        let Ok(store) = store.lock() else {
                            std::thread::sleep(Duration::from_millis(100));
                            continue;
                        };
                        if !store.enabled {
                            Vec::new()
                        } else {
                            let package = shared
                                .lock()
                                .ok()
                                .and_then(|s| s.package.clone());
                            store
                                .profile_for(package.as_deref())
                                .map(|p| {
                                    p.mappings
                                        .iter()
                                        .filter(|m| m.enabled)
                                        .cloned()
                                        .collect()
                                })
                                .unwrap_or_default()
                        }
                    };
                    let focused = !mappings.is_empty() && foreground_is_emulator(&mut fg_cache);
                    let size = shared
                        .lock()
                        .map(|s| s.size)
                        .unwrap_or(fallback_size);
                    let mut seen: Vec<String> = Vec::new();
                    for m in &mappings {
                        seen.push(m.key.clone());
                        let Some(vk) = vk_code(&m.key) else { continue };
                        let down = unsafe { GetAsyncKeyState(vk) } & (0x8000u16 as i16) != 0;
                        let was = prev.insert(m.key.clone(), down).unwrap_or(false);
                        if down && !was && focused {
                            let _ = tx.try_send(input_args(m, size.0, size.1));
                        }
                    }
                    prev.retain(|k, _| seen.contains(k));
                    std::thread::sleep(Duration::from_millis(
                        if mappings.is_empty() { 250 } else { 30 },
                    ));
                }
            });
        }

        Engine { stop }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_store() -> KeymapStore {
        KeymapStore {
            version: 1,
            enabled: true,
            profiles: vec![
                Profile {
                    package: "com.example.game".into(),
                    enabled: true,
                    mappings: vec![
                        Mapping::new("W", 0.2, 0.8),
                        Mapping {
                            key: "Space".into(),
                            x: 0.85,
                            y: 0.9,
                            hold: true,
                            enabled: true,
                        },
                    ],
                },
                Profile {
                    package: ALL_APPS.into(),
                    enabled: true,
                    mappings: vec![Mapping::new("F1", 0.5, 0.5)],
                },
            ],
        }
    }

    #[test]
    fn serde_roundtrip_and_defaults() {
        let store = sample_store();
        let text = serde_json::to_string(&store).unwrap();
        let back: KeymapStore = serde_json::from_str(&text).unwrap();
        assert_eq!(store, back);
        // Old/partial JSON: defaults fill in.
        let partial: KeymapStore =
            serde_json::from_str(r#"{"profiles":[{"package":"com.a.b","mappings":[{"key":"w","x":0.1,"y":0.2}]}]}"#)
                .unwrap();
        assert!(partial.enabled);
        assert!(partial.profiles[0].enabled);
        assert!(!partial.profiles[0].mappings[0].hold);
        assert!(partial.profiles[0].mappings[0].enabled);
        // Garbage loads as empty default, never panics.
        let dir = std::env::temp_dir().join(format!("droidnest-keymap-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("keymaps.json");
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(KeymapStore::load_from(&path), KeymapStore::default());
        // Save/load through disk.
        store.save_to(&path).unwrap();
        assert_eq!(KeymapStore::load_from(&path), store);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_clamps_dedupes_and_drops() {
        let mut store = KeymapStore {
            version: 99,
            enabled: true,
            profiles: vec![
                Profile {
                    package: " com.example.game ".into(),
                    enabled: true,
                    mappings: vec![
                        Mapping::new("w", -1.0, 2.0),
                        Mapping::new("W", 0.3, 0.4), // dup key: last wins
                        Mapping::new("BogusKey", 0.5, 0.5),
                        Mapping::new("esc", f32::NAN, 0.5),
                    ],
                },
                Profile::new("com.example.game"), // dup package: first wins
                Profile::new("not a package"),
                Profile::new("single"),
            ],
        };
        store.sanitize();
        assert_eq!(store.version, 1);
        assert_eq!(store.profiles.len(), 1);
        let p = &store.profiles[0];
        assert_eq!(p.package, "com.example.game");
        assert_eq!(p.mappings.len(), 2);
        assert_eq!(p.mappings[0].key, "W");
        assert_eq!((p.mappings[0].x, p.mappings[0].y), (0.3, 0.4));
        assert_eq!(p.mappings[1].key, "Escape");
        assert_eq!(p.mappings[1].x, 0.5);
    }

    #[test]
    fn coordinate_scaling() {
        assert_eq!(scale(0.0, 0.0, 1080, 1920), (0, 0));
        assert_eq!(scale(1.0, 1.0, 1080, 1920), (1079, 1919));
        assert_eq!(scale(0.5, 0.5, 1080, 1920), (540, 960));
        assert_eq!(scale(0.25, 0.75, 720, 1280), (180, 959));
        // Out-of-range / degenerate inputs clamp, never panic.
        assert_eq!(scale(-3.0, 9.0, 1080, 1920), (0, 1919));
        assert_eq!(scale(f32::NAN, 0.5, 0, 0), (0, 0));
    }

    #[test]
    fn input_args_tap_and_hold() {
        let tap = Mapping::new("W", 0.5, 0.5);
        assert_eq!(input_args(&tap, 1080, 1920), ["input", "tap", "540", "960"]);
        let mut hold = Mapping::new("Space", 1.0, 0.0);
        hold.hold = true;
        assert_eq!(
            input_args(&hold, 1080, 1920),
            ["input", "swipe", "1079", "0", "1079", "0", "600"]
        );
    }

    #[test]
    fn key_parsing() {
        assert_eq!(parse_key("w"), Some("W"));
        assert_eq!(parse_key(" W "), Some("W"));
        assert_eq!(parse_key("space"), Some("Space"));
        assert_eq!(parse_key("spacebar"), Some("Space"));
        assert_eq!(parse_key("ESC"), Some("Escape"));
        assert_eq!(parse_key("ctrl"), Some("Control"));
        assert_eq!(parse_key("up"), Some("ArrowUp"));
        assert_eq!(parse_key("pgdn"), Some("PageDown"));
        assert_eq!(parse_key("f5"), Some("F5"));
        assert_eq!(parse_key("7"), Some("7"));
        assert_eq!(parse_key("-"), Some("Minus"));
        assert_eq!(parse_key("["), Some("OpenBracket"));
        assert_eq!(parse_key("numpad3"), Some("Numpad3"));
        assert_eq!(parse_key(""), None);
        assert_eq!(parse_key("Bogus"), None);
        assert_eq!(parse_key("WW"), None);
        // Every offered key parses to itself and has a VK code.
        for key in ALL_KEYS {
            assert_eq!(parse_key(key), Some(*key), "{key}");
            assert!(vk_code(key).is_some(), "{key} vk");
        }
        assert_eq!(vk_code("W"), Some(0x57));
        assert_eq!(vk_code("Space"), Some(0x20));
        assert_eq!(vk_code("F1"), Some(0x70));
        assert_eq!(vk_code("Numpad0"), Some(0x60));
        assert_eq!(vk_code("Bogus"), None);
    }

    #[test]
    fn egui_key_capture_names() {
        assert_eq!(from_egui_key(egui::Key::W), Some("W"));
        assert_eq!(from_egui_key(egui::Key::Space), Some("Space"));
        assert_eq!(from_egui_key(egui::Key::Num3), Some("3"));
        assert_eq!(from_egui_key(egui::Key::ArrowLeft), Some("ArrowLeft"));
        assert_eq!(from_egui_key(egui::Key::Equals), Some("Equals"));
        assert_eq!(from_egui_key(egui::Key::F9), Some("F9"));
        assert_eq!(from_egui_key(egui::Key::Copy), None);
    }

    #[test]
    fn profile_selection_fallback() {
        let store = sample_store();
        assert_eq!(
            store.profile_for(Some("com.example.game")).unwrap().package,
            "com.example.game"
        );
        assert_eq!(
            store.profile_for(Some("com.other.app")).unwrap().package,
            ALL_APPS
        );
        assert_eq!(store.profile_for(None).unwrap().package, ALL_APPS);
        // Disabled specific profile falls back; disabled fallback = none.
        let mut store = sample_store();
        store.profiles[0].enabled = false;
        assert_eq!(
            store.profile_for(Some("com.example.game")).unwrap().package,
            ALL_APPS
        );
        store.profiles[1].enabled = false;
        assert!(store.profile_for(Some("com.example.game")).is_none());
    }

    #[test]
    fn ensure_profile_validates() {
        let mut store = KeymapStore::default();
        assert_eq!(store.ensure_profile("com.example.game"), Some(0));
        assert_eq!(store.ensure_profile("com.example.game"), Some(0));
        assert_eq!(store.ensure_profile("*"), Some(1));
        assert_eq!(store.ensure_profile("nope"), None);
        assert_eq!(store.ensure_profile(""), None);
        assert_eq!(store.profiles.len(), 2);
        assert!(valid_package("com.example.game"));
        assert!(valid_package("*"));
        assert!(!valid_package("com.example-game"));
        assert!(!valid_package(".com.example"));
        assert!(!valid_package("com..example"));
    }

    #[test]
    fn log_strings_wired() {
        // Also keeps the i18n re-export used on non-Windows,
        // where the capture engine (its only caller) is cfg'd out.
        assert!(crate::i18n::keymap_log().log_failed.contains("{error}"));
    }

    #[test]
    fn wm_size_and_foreground_parsing() {
        assert_eq!(
            parse_wm_size("Physical size: 1080x1920\n"),
            Some((1080, 1920))
        );
        assert_eq!(
            parse_wm_size("Physical size: 1080x1920\nOverride size: 720x1280\n"),
            Some((720, 1280))
        );
        assert_eq!(parse_wm_size("garbage"), None);
        assert_eq!(
            parse_foreground_package(
                "    topResumedActivity=ActivityRecord{abc u0 com.example.game/.MainActivity t42}"
            ),
            Some("com.example.game".to_string())
        );
        assert_eq!(
            parse_foreground_package(
                "  mResumedActivity: ActivityRecord{abc u0 com.foo.bar/com.foo.bar.Home t1}"
            ),
            Some("com.foo.bar".to_string())
        );
        assert_eq!(
            parse_foreground_package(
                "  mCurrentFocus=Window{abc u0 com.example.game/com.example.game.Main}"
            ),
            Some("com.example.game".to_string())
        );
        assert_eq!(parse_foreground_package("nothing here"), None);
    }
}
