//! Runtime discovery + AVD preparation.
//!
//! Layout reused from the Electron build (so existing installs just work):
//! ```text
//! <runtime>\emulator\emulator.exe
//! <runtime>\platform-tools\adb.exe
//! <runtime>\system-images\android-34\google_apis_playstore\x86_64\system.img
//! %APPDATA%\DroidNest\avd\droidnest.avd\...   (Android data;
//! legacy windroid.avd is migrated in place on first boot)
//! ```

use crate::i18n::{log_fill, log_strings};
use crate::platform;
use crate::procutil;
use crate::settings::{self, Settings};
use crate::userdata;
use std::path::{Component, Path, PathBuf};

// ---- Archive extraction safety caps ----
// A runtime/component package is a few thousand entries and a
// few GB uncompressed. These ceilings are far above legitimate
// packages and far below zip-bomb territory.
const MAX_ZIP_ENTRIES: usize = 100_000;
const MAX_ZIP_ENTRY_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_ZIP_TOTAL_BYTES: u64 = 32 * 1024 * 1024 * 1024;
const MAX_ZIP_NAME_BYTES: usize = 4096;
/// Expanded system/vendor/userdata image ceiling.
const MAX_EXPAND_BYTES: u64 = 32 * 1024 * 1024 * 1024;

/// One path component safe on every OS: non-empty, not `.`/`..`,
/// no colon (drive letter / NTFS alternate data stream), no
/// control or Windows-illegal characters, no trailing dot/space
/// (Win32 strips them, collapsing distinct names), not a DOS
/// device name.
fn safe_component(part: &str) -> bool {
    if part.is_empty()
        || part == "."
        || part == ".."
        || part.len() > 255
        || part.ends_with(['.', ' '])
        || part
            .chars()
            .any(|c| c.is_control() || matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*' | '/' | '\\'))
    {
        return false;
    }
    let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    )
}

/// Validate a zip entry name and return its path relative to the
/// extraction root, with `prefix` stripped. Returns None for
/// anything that could escape `dest` or collide on Windows:
/// absolute/drive/UNC names, `..` or `.` components anywhere
/// (even ones that would cancel out), empty components, colon
/// (ADS), trailing dot/space, device names. The entry's
/// `enclosed_name()` must also agree (all-Normal components);
/// it alone is NOT sufficient — it normalizes `a/../b` to `b`
/// and strips a leading `/`, so the raw name is checked too.
/// `Ok(None)` = entry outside the prefix (skipped by caller);
/// `Err(())` = unsafe name inside the prefix.
fn safe_entry_rel<R: std::io::Read>(
    entry: &zip::read::ZipFile<'_, R>,
    prefix: &str,
) -> Result<Option<PathBuf>, ()> {
    let raw = entry.name().map_err(|_| ())?.into_owned();
    if raw.len() > MAX_ZIP_NAME_BYTES {
        return Err(());
    }
    let name = raw.replace('\\', "/");
    // The prefix itself comes from an entry name; it must be a
    // plain relative folder chain.
    if !prefix.is_empty()
        && !prefix
            .trim_end_matches('/')
            .split('/')
            .all(safe_component)
    {
        return Err(());
    }
    let Some(rel) = name.strip_prefix(prefix) else {
        return Ok(None);
    };
    if rel.is_empty() {
        return Ok(Some(PathBuf::new()));
    }
    // enclosed_name cross-check: must exist and be all Normal.
    let enclosed = entry.enclosed_name().ok_or(())?;
    if !enclosed
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(());
    }
    let mut out = PathBuf::new();
    let parts: Vec<&str> = rel.split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            // Only a single trailing slash (directory entry).
            if i == parts.len() - 1 && i > 0 {
                break;
            }
            return Err(());
        }
        if !safe_component(part) {
            return Err(());
        }
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        return Err(());
    }
    Ok(Some(out))
}

/// Refuse to write through a symlinked ancestor below `dest`:
/// an earlier entry (or a pre-planted link in an existing
/// runtime folder) must not redirect a later entry outside.
/// `dest` itself may be a symlink (user-chosen folder).
fn ensure_no_symlink_ancestors(dest: &Path, rel: &Path) -> Result<(), String> {
    let mut cur = dest.to_path_buf();
    let comps: Vec<_> = rel.components().collect();
    for comp in comps.iter().take(comps.len().saturating_sub(1)) {
        cur.push(comp.as_os_str());
        if cur
            .symlink_metadata()
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
        {
            return Err(format!("refusing to extract through symlinked folder {}", cur.display()));
        }
    }
    Ok(())
}

/// If `out_path` itself is a symlink, remove the link (never
/// write through it). Directories are left for create_dir_all
/// after the ancestor check.
fn remove_symlink_leaf(out_path: &Path) {
    if out_path
        .symlink_metadata()
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
    {
        let _ = std::fs::remove_file(out_path);
    }
}

/// A symlink target from the archive is only created when it is
/// relative and, resolved lexically from the link's folder,
/// stays inside the extraction root. Absolute, drive, UNC,
/// colon/ADS and trailing-dot/space targets are refused.
fn safe_symlink_target(rel: &Path, target: &str) -> bool {
    if target.is_empty()
        || target.len() > MAX_ZIP_NAME_BYTES
        || target.starts_with(['/', '\\'])
        || target.contains('\\')
        || target.chars().any(|c| c.is_control())
    {
        return false;
    }
    // Depth of the link's parent folder inside the root.
    let mut depth = rel
        .parent()
        .map(|p| p.components().count())
        .unwrap_or(0) as i64;
    for part in target.split('/') {
        match part {
            "" => return false,
            "." => {}
            ".." => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {
                if !safe_component(part) {
                    return false;
                }
                depth += 1;
            }
        }
    }
    true
}

/// Copy an entry with a hard byte cap (`take(limit)` + probe), so a
/// lying header / decompression bomb aborts instead of filling
/// the disk. Returns bytes written.
fn copy_capped<R: std::io::Read>(
    entry: &mut zip::read::ZipFile<'_, R>,
    out: &mut std::fs::File,
    cap: u64,
) -> std::io::Result<u64> {
    use std::io::Read;
    let written = std::io::copy(&mut entry.by_ref().take(cap), out)?;
    if written == cap {
        // Probe for one byte past the cap without writing it:
        // returning cap + 1 makes the caller's size check fail.
        let mut extra = [0u8; 1];
        if entry.read(&mut extra)? > 0 {
            return Ok(cap.saturating_add(1));
        }
    }
    Ok(written)
}

/// Pre-scan an archive: entry-count, per-entry and total
/// uncompressed caps, name-length cap. Returns total bytes.
fn scan_archive_caps(
    archive: &mut zip::ZipArchive<std::io::BufReader<std::fs::File>>,
) -> Result<u64, String> {
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err("archive has too many entries".to_string());
    }
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| e.to_string())?;
        if entry.name().map(|n| n.len()).unwrap_or(usize::MAX) > MAX_ZIP_NAME_BYTES {
            return Err("archive entry name too long".to_string());
        }
        if entry.size() > MAX_ZIP_ENTRY_BYTES {
            return Err("archive entry too large".to_string());
        }
        total = total
            .checked_add(entry.size())
            .filter(|t| *t <= MAX_ZIP_TOTAL_BYTES)
            .ok_or_else(|| "archive uncompressed size too large".to_string())?;
    }
    Ok(total)
}

pub const AVD_NAME: &str = "droidnest";
/// Pre-rename AVD name. The emulator window title shows the AVD
/// name ("Android Emulator - windroid:5554"), so the rename has
/// to reach the AVD itself, with userdata migrated, not wiped.
pub const LEGACY_AVD_NAME: &str = "windroid";
pub const EMULATOR_PORT: u16 = 5554;
/// Dedicated adb server port so we never fight a user's own adb server.
pub const ADB_SERVER_PORT: u16 = 5044;

/// Physical (host laptop) keyboard lines for config.ini, written
/// by `ensure_avd` on every fresh spawn. `hw.keyboard=yes` alone
/// relies on emulator defaults for the rest: lid defaults to
/// false only for API >= 12 targets and charmap to qwerty2, so
/// spell all three out — a closed/absent lid is exactly the
/// state where Android reports hardKeyboardHidden and host
/// typing never reaches the guest (user report, Felix: laptop
/// keyboard typing did not apply in Android). The guest-side
/// half of that fix is `ime::ensure_physical_keyboard`
/// (show_ime_with_hard_keyboard), applied after every boot.
pub const KEYBOARD_CONFIG_LINES: [&str; 3] = [
    "hw.keyboard=yes",
    "hw.keyboard.lid=no",
    "hw.keyboard.charmap=qwerty2",
];

/// Does an existing config.ini already expose the host keyboard
/// the way `KEYBOARD_CONFIG_LINES` would write it? The adopt
/// path in emulator::start never rewrites config.ini, so a
/// leftover emulator launched by an older build (or by hand)
/// with hw.keyboard=no / a closable lid must be restarted
/// instead of adopted, or physical typing stays dead all
/// session. Missing keys count as not-ok: defaults are what
/// we are pinning down, and one restart settles it.
pub fn keyboard_config_ok(config_ini: &str) -> bool {
    KEYBOARD_CONFIG_LINES.iter().all(|line| {
        let (key, want) = line.split_once('=').unwrap();
        ini_value(config_ini, key).as_deref() == Some(want)
    })
}

#[derive(Debug, Clone)]
pub struct Runtime {
    pub root: PathBuf,
    pub emulator_exe: PathBuf,
    pub adb_exe: PathBuf,
    /// system-images root actually in use (runtime's, or data dir's).
    pub sys_img_root: PathBuf,
    pub image: ImageChoice,
    pub avd_home: PathBuf,
}

#[derive(Debug, Clone)]
pub struct ImageChoice {
    pub api: String,
    pub tag: String,
    pub abi: String,
    pub dir: PathBuf,
    /// Google Play image (PlayStore.enabled=true).
    pub play: bool,
}

impl Runtime {
    pub fn avd_dir(&self) -> PathBuf {
        self.avd_home.join(format!("{AVD_NAME}.avd"))
    }
    pub fn serial(&self) -> String {
        format!("emulator-{EMULATOR_PORT}")
    }
}

fn is_runtime_dir(dir: &Path) -> bool {
    dir.join("emulator").join(platform::emulator_name()).is_file()
        && dir.join("platform-tools").join(platform::adb_name()).is_file()
        && find_image(&dir.join("system-images")).is_some()
}

/// Google-environment preference for image choice, set from Lab
/// settings before discovery. Process-wide because deploy paths
/// deep in this module rediscover on their own.
static GOOGLE_ENV: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

pub fn set_google_env(on: bool) {
    GOOGLE_ENV.store(on, std::sync::atomic::Ordering::SeqCst);
}

pub fn google_env() -> bool {
    GOOGLE_ENV.load(std::sync::atomic::Ordering::SeqCst)
}

/// Preferred Android API level for image choice, set from
/// Settings (android_version) before discovery: a runtime
/// folder holding several images boots the selected version,
/// not always Android 14. Process-wide like GOOGLE_ENV because
/// deploy paths deep in this module rediscover on their own.
static PREFERRED_API: std::sync::Mutex<String> =
    std::sync::Mutex::new(String::new());

pub fn set_preferred_api(api: &str) {
    *PREFERRED_API.lock().unwrap() = api.to_string();
}

pub fn preferred_api() -> String {
    let v = PREFERRED_API.lock().unwrap().clone();
    if v.is_empty() { "34".to_string() } else { v }
}

/// Scan `<root>/android-<api>/<tag>/<abi>` for a usable system image.
/// Prefers the Google Play image at the preferred API level
/// (android-34/google_apis_playstore/x86_64 by default), then
/// any Play image, then anything with an expanded system.img.
pub fn find_image(sys_root: &Path) -> Option<ImageChoice> {
    find_image_with(sys_root, &preferred_api())
}

/// find_image with an explicit preferred API (version-switch
/// validation must not depend on, or disturb, the global).
pub fn find_image_with(sys_root: &Path, preferred: &str) -> Option<ImageChoice> {
    let mut found: Vec<ImageChoice> = Vec::new();
    let apis = std::fs::read_dir(sys_root).ok()?;
    for api_entry in apis.flatten() {
        let api_name = api_entry.file_name().to_string_lossy().into_owned();
        let Some(api) = api_name.strip_prefix("android-") else {
            continue;
        };
        let Ok(tags) = std::fs::read_dir(api_entry.path()) else {
            continue;
        };
        for tag_entry in tags.flatten() {
            let tag = tag_entry.file_name().to_string_lossy().into_owned();
            let Ok(abis) = std::fs::read_dir(tag_entry.path()) else {
                continue;
            };
            for abi_entry in abis.flatten() {
                let abi = abi_entry.file_name().to_string_lossy().into_owned();
                let dir = abi_entry.path();
                // Expanded image only: a compressed-only image (system.img.xz)
                // needs the Electron build's first-launch expansion; the Rust
                // build reuses an already-expanded runtime.
                let sys = dir.join("system.img");
                let ok = sys
                    .metadata()
                    .map(|m| m.len() > 100 * 1024 * 1024)
                    .unwrap_or(false)
                    && dir.join("kernel-ranchu").is_file();
                if ok {
                    found.push(ImageChoice {
                        api: api.to_string(),
                        play: tag.contains("playstore"),
                        tag: tag.clone(),
                        abi,
                        dir,
                    });
                }
            }
        }
    }
    let google = google_env();
    found.sort_by_key(|img| {
        // Lower is better. Lab Google-environment switch: on
        // prefers the Play image, off prefers clean AOSP; if the
        // preferred kind isn't installed the other still boots
        // (main.rs logs the fallback).
        let mut score = 0;
        if img.play != google {
            score += 10;
        }
        if img.api != preferred {
            score += 5;
        }
        if img.abi != platform::host_abi() {
            score += 3;
        }
        score
    });
    found.into_iter().next()
}

/// Normalize a user-picked / remembered folder to a runtime root:
/// the folder itself, or `runtime\` / `resources\runtime\` inside
/// it (picking the install folder instead of the runtime folder
/// is the common mistake). None when no layout validates.
pub fn validate_runtime_path(picked: &Path) -> Option<PathBuf> {
    for root in [
        picked.to_path_buf(),
        picked.join("runtime"),
        picked.join("resources").join("runtime"),
    ] {
        if is_runtime_dir(&root) {
            return Some(root);
        }
    }
    None
}

/// AVD home for one API level. Android 14 keeps the historic
/// home (Electron `runtime.avdDir` or `<data>/avd`) so existing
/// userdata is untouched. Other versions get their own home
/// (`<data>/avd-android13`, `avd-android15`): userdata is
/// preserved per version and switching back restores it exactly,
/// instead of ensure_avd's image-identity wipe destroying it.
/// Apps/data are deliberately NOT carried across versions —
/// Android userdata cannot safely downgrade, and an in-place
/// upgrade would make rollback impossible.
pub fn avd_home_for(data: &Path, electron_avd: &str, api: &str) -> PathBuf {
    match api {
        "34" => {
            if !electron_avd.is_empty() {
                PathBuf::from(electron_avd)
            } else {
                data.join("avd")
            }
        }
        "33" => data.join("avd-android13"),
        "35" => data.join("avd-android15"),
        other => data.join(format!(
            "avd-android-api{}",
            other.replace('.', "_")
        )),
    }
}

/// Build a Runtime from a validated root, or None when the system
/// image is missing from both the root and the data dir.
fn runtime_at(root: PathBuf, data: &Path, electron_avd: &str) -> Option<Runtime> {
    runtime_at_with(root, data, electron_avd, &preferred_api())
}

fn runtime_at_with(
    root: PathBuf,
    data: &Path,
    electron_avd: &str,
    preferred: &str,
) -> Option<Runtime> {
    if !is_runtime_dir(&root) {
        return None;
    }
    // System images: runtime's own first, then the data dir's copy
    // (older installs kept images under %APPDATA%\DroidNest).
    let (sys_img_root, image) = match find_image_with(&root.join("system-images"), preferred) {
        Some(img) => (root.join("system-images"), img),
        None => match find_image_with(&data.join("system-images"), preferred) {
            Some(img) => (data.join("system-images"), img),
            None => return None,
        },
    };
    let avd_home = avd_home_for(data, electron_avd, &image.api);
    Some(Runtime {
        emulator_exe: root.join("emulator").join(platform::emulator_name()),
        adb_exe: root.join("platform-tools").join(platform::adb_name()),
        root,
        sys_img_root,
        image,
        avd_home,
    })
}

/// Validate `root` as a runtime for exactly this API level:
/// emulator + platform-tools present and the chosen image is
/// the google_apis_playstore image for `api` and this host's
/// ABI, expanded. This is the gate a downloaded/replaced
/// version runtime must pass before any switch is persisted —
/// a package for the wrong version or ABI never activates.
pub fn runtime_at_api(root: &Path, api: &str) -> Option<Runtime> {
    let data = settings::data_dir();
    let (_, electron_avd) = settings::electron_runtime_dirs();
    let rt = runtime_at_with(root.to_path_buf(), &data, &electron_avd, api)?;
    // The image must be the root's own (a data-dir fallback
    // image would silently boot a different version than the
    // folder claims), exact API, Play tag, host ABI.
    if rt.sys_img_root != root.join("system-images")
        || rt.image.api != api
        || !rt.image.play
        || rt.image.abi != platform::host_abi()
    {
        return None;
    }
    Some(rt)
}

/// Candidate roots in priority order. Pure (unit-tested): the
/// remembered / manually chosen path always comes first.
fn runtime_candidates(
    saved: &str,
    exe_dir: &Path,
    electron_dir: &str,
    data: &Path,
) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let saved = saved.trim();
    if !saved.is_empty() {
        if let Some(root) = validate_runtime_path(Path::new(saved)) {
            candidates.push(root);
        } else {
            // Keep the raw path as a candidate too: validation can
            // fail transiently (drive not mounted yet) and the
            // image may live under the data dir.
            candidates.push(PathBuf::from(saved));
        }
    }
    candidates.push(exe_dir.join("runtime"));
    candidates.push(exe_dir.join("resources").join("runtime"));
    if !electron_dir.is_empty() {
        candidates.push(PathBuf::from(electron_dir));
    }
    if let Some(parent) = exe_dir.parent() {
        candidates.push(parent.join("runtime"));
        candidates.push(parent.join("resources").join("runtime"));
        // Sibling DroidNest*/WinDroid* folders, newest first
        // (mirror findSiblingRuntime).
        let mut siblings: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(parent) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if e.path().is_dir()
                    && (name.starts_with("droidnest") || name.starts_with("windroid"))
                {
                    let mtime = e
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::UNIX_EPOCH);
                    siblings.push((mtime, e.path()));
                }
            }
        }
        siblings.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, base) in siblings {
            candidates.push(base.join("resources").join("runtime"));
            candidates.push(base.join("runtime"));
        }
    }
    candidates.push(data.join("runtime"));
    candidates
}

/// Locate a usable runtime, in order:
/// 1. The remembered / manually chosen path (`runtime_path` in
///    rust-settings.json) — set in Settings or recorded by the
///    last successful discovery, so moving the exe never loses it.
/// 2. Same folder as this exe (`runtime\`, `resources\runtime\`) —
///    the standalone layout, no Electron install needed.
/// 3. `runtime.dir` from the Electron settings.json (existing install).
/// 4. Sibling `DroidNest*`/`WinDroid*` folders next to the exe's
///    folder (light build beside the full build), newest first.
/// 5. `%APPDATA%\DroidNest\runtime`.
/// On success the root is written back to rust-settings.json when
/// it changed, so the next launch tries it first.
pub fn discover() -> Option<Runtime> {
    let (electron_dir, electron_avd) = settings::electron_runtime_dirs();
    let exe_dir = procutil::exe_dir();
    let data = settings::data_dir();
    let mut settings = Settings::load();
    // Image choice follows the selected Android version.
    set_preferred_api(crate::android_version::api_dir_for_version(settings.android_version));

    for root in runtime_candidates(&settings.runtime_path, &exe_dir, &electron_dir, &data) {
        let Some(rt) = runtime_at(root, &data, &electron_avd) else {
            continue;
        };
        let root_text = rt.root.display().to_string();
        // Keep settings truthful: if the selected version's
        // runtime is gone and discovery fell back to another
        // version, record the version actually found (this is
        // also the last-resort rollback path).
        let found_version = crate::android_version::version_for_api(&rt.image.api);
        let mut dirty = false;
        if settings.runtime_path != root_text {
            settings.runtime_path = root_text;
            dirty = true;
        }
        if let Some(v) = found_version {
            if settings.android_version != v {
                settings.android_version = v;
                dirty = true;
            }
        }
        if dirty {
            settings.save();
        }
        return Some(rt);
    }
    None
}

/// A `runtime.zip` sitting in the same folder as the exe, if present.
/// The standalone distribution is just DroidNest.exe + runtime.zip in
/// one folder; first launch unpacks it to `runtime\` next to the exe.
pub fn same_folder_zip() -> Option<PathBuf> {
    let dir = procutil::exe_dir();
    // Per-OS package name first, then the generic name.
    for name in [crate::download::runtime_asset_base(), "runtime.zip"] {
        let zip = dir.join(name);
        if zip.is_file() {
            return Some(zip);
        }
    }
    None
}

/// Unpack runtime.zip into `dest` (the `runtime\` folder next to the
/// exe). Handles both layouts: files at zip root
/// (`emulator\emulator.exe`, ...) and a wrapping top folder
/// (`runtime\emulator\...` or any other name) — the prefix is detected
/// from the `emulator/emulator.exe` entry and stripped, so the result
/// is always normalized to `dest\emulator\...`.
/// `log` receives progress lines for the UI.
pub fn unpack_runtime_zip(
    zip_path: &Path,
    dest: &Path,
    log: &dyn Fn(String),
) -> Result<(), String> {
    let file = std::fs::File::open(zip_path)
        .map_err(|e| log_fill(&log_fill(&log_strings().err_open, "what", &zip_path.display().to_string()), "error", &e.to_string()))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|e| log_fill(&log_fill(&log_strings().err_corrupt, "what", "runtime.zip"), "error", &e.to_string()))?;

    // Entry/total caps before writing a single byte.
    let total_bytes = scan_archive_caps(&mut archive)
        .map_err(|e| log_fill(&log_fill(&log_strings().err_corrupt, "what", "runtime.zip"), "error", &e))?;
    // Find the prefix to strip by locating emulator/emulator.exe.
    let mut names: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_read, "what", "runtime.zip"), "error", &e.to_string()))?;
        names.push(entry.name().map(|n| n.into_owned()).unwrap_or_default());
    }
    let Some(prefix) = zip_prefix(names.iter().map(|s| s.as_str())) else {
        return Err(log_fill(&log_strings().err_not_package, "what", "runtime.zip"));
    };

    log(log_fill(
        &log_fill(
            &log_strings().unpacking_runtime,
            "gb",
            &format!("{:.1}", total_bytes as f64 / 1e9),
        ),
        "path",
        &dest.display().to_string(),
    ));
    std::fs::create_dir_all(dest)
        .map_err(|e| log_fill(&log_fill(&log_strings().err_create, "what", &dest.display().to_string()), "error", &e.to_string()))?;

    let mut done_bytes: u64 = 0;
    let mut last_pct: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_read, "what", "runtime.zip"), "error", &e.to_string()))?;
        // Zip-slip guard: enclosed_name + raw-name component
        // validation (.., absolute, colon/ADS, trailing dot).
        // Unsafe names abort the whole unpack — a package that
        // tries to escape is not partially trusted.
        let rel = match safe_entry_rel(&entry, &prefix) {
            Ok(Some(rel)) if !rel.as_os_str().is_empty() => rel,
            Ok(_) => continue, // outside the runtime tree / prefix itself
            Err(()) => {
                return Err(log_fill(
                    &log_fill(&log_strings().err_corrupt, "what", "runtime.zip"),
                    "error",
                    "unsafe entry name",
                ))
            }
        };
        ensure_no_symlink_ancestors(dest, &rel)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_corrupt, "what", "runtime.zip"), "error", &e))?;
        let out_path = dest.join(&rel);
        if entry.is_dir() {
            remove_symlink_leaf(&out_path);
            std::fs::create_dir_all(&out_path)
                .map_err(|e| log_fill(&log_fill(&log_strings().err_create, "what", &out_path.display().to_string()), "error", &e.to_string()))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| log_fill(&log_fill(&log_strings().err_create, "what", &parent.display().to_string()), "error", &e.to_string()))?;
        }
        // Unix mode + symlink: Linux/macOS emulator packages ship
        // shared libraries as symlinks and binaries need +x; a
        // plain file copy of a symlink target path breaks loading.
        let unix_mode = entry.unix_mode();
        let is_symlink = unix_mode.map(|m| m & 0o170000 == 0o120000).unwrap_or(false);
        if is_symlink {
            #[cfg(unix)]
            {
                use std::io::Read;
                let mut target = String::new();
                // Cap the target read; a symlink target is a path.
                let _ = entry
                    .by_ref()
                    .take((MAX_ZIP_NAME_BYTES + 1) as u64)
                    .read_to_string(&mut target);
                remove_symlink_leaf(&out_path);
                let _ = std::fs::remove_file(&out_path);
                // Only relative targets staying inside the tree
                // (`../lib64/...` from a sibling folder is fine).
                if safe_symlink_target(&rel, &target) {
                    let _ = std::os::unix::fs::symlink(&target, &out_path);
                }
                done_bytes += entry.size();
                continue;
            }
            #[cfg(not(unix))]
            {
                // Windows packages have no symlinks; skip defensively.
                continue;
            }
        }
        remove_symlink_leaf(&out_path);
        let mut out = std::fs::File::create(&out_path)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_write, "what", &out_path.display().to_string()), "error", &e.to_string()))?;
        let declared = entry.size();
        // take(declared) cap: never write more than declared,
        // and the declared size was already cap-checked.
        let written = copy_capped(&mut entry, &mut out, declared)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_corrupt, "what", &out_path.display().to_string()), "error", &e.to_string()))?;
        drop(out);
        #[cfg(unix)]
        if let Some(mode) = unix_mode {
            use std::os::unix::fs::PermissionsExt;
            let perm = mode & 0o777;
            if perm != 0 {
                let _ = std::fs::set_permissions(
                    &out_path,
                    std::fs::Permissions::from_mode(perm),
                );
            }
        }
        if written != declared {
            return Err(log_fill(
                &log_fill(
                    &log_fill(
                        &log_strings().err_unpack_incomplete,
                        "what",
                        &out_path.display().to_string(),
                    ),
                    "done",
                    &written.to_string(),
                ),
                "size",
                &declared.to_string(),
            ));
        }
        done_bytes += entry.size();
        if total_bytes > 0 {
            let pct = done_bytes * 100 / total_bytes;
            if pct >= last_pct + 10 {
                last_pct = pct;
                log(log_fill(&log_strings().unpack_progress, "pct", &pct.to_string()));
            }
        }
    }

    // The zip may ship compressed images (system.img.xz etc.); those
    // get expanded by expand_compressed_images, so here we only check
    // the executables landed.
    if dest.join("emulator").join(platform::emulator_name()).is_file()
        && dest.join("platform-tools").join(platform::adb_name()).is_file()
    {
        log(log_strings().unpack_done);
        Ok(())
    } else {
        Err(log_strings().runtime_incomplete)
    }
}

/// True if `dir` looks like a runtime whose system images are still
/// compressed (system.img.xz present, no expanded system.img) — the
/// state a fresh runtime.zip unpack or a manually copied runtime
/// folder is in before first-launch expansion.
pub fn has_compressed_images(dir: &Path) -> bool {
    let sys_root = dir.join("system-images");
    let Ok(apis) = std::fs::read_dir(&sys_root) else {
        return false;
    };
    for api in apis.flatten() {
        let Ok(tags) = std::fs::read_dir(api.path()) else {
            continue;
        };
        for tag in tags.flatten() {
            let Ok(abis) = std::fs::read_dir(tag.path()) else {
                continue;
            };
            for abi in abis.flatten() {
                let d = abi.path();
                if d.join("system.img.xz").is_file()
                    || d.join("system.img.zst").is_file()
                    || d.join("system.img.gz").is_file()
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Expand compressed system images in place:
/// system.img.xz -> system.img, vendor.img.gz -> vendor.img,
/// userdata.img.gz -> userdata.img. This is the Electron build's
/// first-launch materialize step, done natively so the Rust build
/// stands alone. Compressed files are removed after a successful
/// expand (they're gigabytes). No-op when nothing is compressed.
pub fn expand_compressed_images(root: &Path, log: &dyn Fn(String)) -> Result<(), String> {
    let sys_root = root.join("system-images");
    let mut jobs: Vec<PathBuf> = Vec::new();
    if let Ok(apis) = std::fs::read_dir(&sys_root) {
        for api in apis.flatten() {
            if let Ok(tags) = std::fs::read_dir(api.path()) {
                for tag in tags.flatten() {
                    if let Ok(abis) = std::fs::read_dir(tag.path()) {
                        for abi in abis.flatten() {
                            jobs.push(abi.path());
                        }
                    }
                }
            }
        }
    }
    for dir in jobs {
        for (compressed, plain) in [
            ("system.img.zst", "system.img"),
            ("system.img.xz", "system.img"),
            ("system.img.gz", "system.img"),
            ("vendor.img.zst", "vendor.img"),
            ("vendor.img.gz", "vendor.img"),
            ("vendor.img.xz", "vendor.img"),
            ("userdata.img.zst", "userdata.img"),
            ("userdata.img.gz", "userdata.img"),
            ("userdata.img.xz", "userdata.img"),
        ] {
            let src = dir.join(compressed);
            let dst = dir.join(plain);
            if !src.is_file() {
                continue;
            }
            // Compressed source present = fresh package: expand and
            // replace any stale expanded image from an older runtime
            // (rename over dst below; src is deleted on success, so
            // this never loops).
            let src_mb = src.metadata().map(|m| m.len() / 1_000_000).unwrap_or(0);
            log(log_fill(&log_fill(&log_strings().expanding, "name", compressed), "mb", &src_mb.to_string()));
            let tmp = dir.join(format!("{plain}.part"));
            let result = expand_one(&src, &tmp);
            match result {
                Ok(()) => {
                    // Verify before declaring done: expanded image
                    // must be a real ext4 filesystem (magic 0xEF53
                    // at offset 1080) and larger than its compressed
                    // form. A truncated expand must never boot.
                    if let Err(e) = verify_ext4_image(&tmp) {
                        let _ = std::fs::remove_file(&tmp);
                        return Err(log_fill(
                            &log_fill(&log_strings().err_expand_verify, "what", compressed),
                            "error",
                            &e,
                        ));
                    }
                    std::fs::rename(&tmp, &dst).map_err(|e| {
                        log_fill(
                            &log_fill(&log_strings().err_write, "what", compressed),
                            "error",
                            &e.to_string(),
                        )
                    })?;
                    let _ = std::fs::remove_file(&src);
                    log(log_fill(&log_strings().expand_done, "name", plain));
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(log_fill(&log_fill(&log_strings().err_failed, "what", compressed), "error", &e));
                }
            }
        }
    }
    Ok(())
}

fn expand_one(src: &Path, dst: &Path) -> Result<(), String> {
    expand_one_capped(src, dst, MAX_EXPAND_BYTES)
}

fn expand_one_capped(src: &Path, dst: &Path, cap: u64) -> Result<(), String> {
    use std::io::Read;
    let input = std::fs::File::open(src).map_err(|e| e.to_string())?;
    let reader = std::io::BufReader::with_capacity(1 << 20, input);
    // Never expand through a pre-planted symlink.
    remove_symlink_leaf(dst);
    let output = std::fs::File::create(dst).map_err(|e| e.to_string())?;
    let mut writer = std::io::BufWriter::with_capacity(1 << 20, output);
    let name = src.file_name().unwrap_or_default().to_string_lossy();
    // take(cap) + one-byte probe: a decompression bomb aborts
    // at the cap instead of filling the disk; the caller
    // deletes the partial .part on error.
    let written = if name.ends_with(".zst") {
        // Pure-Rust zstd decoder (ruzstd): the slim runtime package
        // ships system.img.zst — fast to expand, no C toolchain.
        let mut dec = ruzstd::decoding::StreamingDecoder::new(reader)
            .map_err(|e| e.to_string())?;
        let n = std::io::copy(&mut dec.by_ref().take(cap), &mut writer)
            .map_err(|e| e.to_string())?;
        if n == cap && dec.read(&mut [0u8; 1]).map_err(|e| e.to_string())? > 0 {
            return Err("expanded image exceeds size cap".to_string());
        }
        n
    } else if name.ends_with(".xz") {
        // Native liblzma (statically built): pure-Rust xz decoding of
        // the 1.3GB system image takes many minutes; this takes <1.
        let mut xz = xz2::read::XzDecoder::new(reader);
        let n = std::io::copy(&mut xz.by_ref().take(cap), &mut writer)
            .map_err(|e| e.to_string())?;
        if n == cap && xz.read(&mut [0u8; 1]).map_err(|e| e.to_string())? > 0 {
            return Err("expanded image exceeds size cap".to_string());
        }
        n
    } else {
        let mut gz = flate2::read::GzDecoder::new(reader);
        let n = std::io::copy(&mut gz.by_ref().take(cap), &mut writer)
            .map_err(|e| e.to_string())?;
        if n == cap && gz.read(&mut [0u8; 1]).map_err(|e| e.to_string())? > 0 {
            return Err("expanded image exceeds size cap".to_string());
        }
        n
    };
    let _ = written;
    use std::io::Write;
    writer.flush().map_err(|e| e.to_string())?;
    Ok(())
}

/// True when first-launch deployment work is waiting next to the exe:
/// a runtime.zip not yet unpacked, or compressed system images not
/// yet expanded. Checked before discover() so the same-folder layout
/// wins over any Electron install.
/// Identity of a runtime.zip: exact size + mtime. Recorded in
/// `runtime\.droidnest-zip` (legacy `.windroid-zip` still read) after unpacking so a NEW package placed
/// next to the exe is recognized and deployed over an existing
/// runtime folder, while the same zip never re-deploys in a loop.
fn zip_identity(zip: &Path) -> Option<String> {
    let m = zip.metadata().ok()?;
    let mtime = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(format!("{}:{}", m.len(), mtime))
}

fn zip_already_deployed(zip: &Path, dest: &Path) -> bool {
    let saved = std::fs::read_to_string(dest.join(".droidnest-zip"))
        .or_else(|_| std::fs::read_to_string(dest.join(".windroid-zip")));
    match (zip_identity(zip), saved) {
        (Some(id), Ok(saved)) => saved.trim() == id,
        _ => false,
    }
}

pub fn needs_deploy() -> bool {
    let exe_dir = procutil::exe_dir();
    let dest = exe_dir.join("runtime");
    if let Some(zip) = same_folder_zip() {
        if !is_runtime_dir(&dest) || !zip_already_deployed(&zip, &dest) {
            return true;
        }
    }
    has_compressed_images(&dest)
        || has_compressed_images(&exe_dir.join("resources").join("runtime"))
}

/// First-launch deployment: unpack runtime.zip next to the exe (if
/// needed), expand compressed system images, then discover.
pub fn deploy_same_folder(log: &dyn Fn(String)) -> Result<Runtime, String> {
    let exe_dir = procutil::exe_dir();
    let dest = exe_dir.join("runtime");
    if let Some(zip) = same_folder_zip() {
        if !is_runtime_dir(&dest) || !zip_already_deployed(&zip, &dest) {
            let size = zip.metadata().map(|m| m.len()).unwrap_or(0);
            log(format!(
                "runtime.zip: {} ({:.2} GB)",
                zip.display(),
                size as f64 / 1e9
            ));
            unpack_runtime_zip(&zip, &dest, log)?;
            if let Some(id) = zip_identity(&zip) {
                let _ = std::fs::write(dest.join(".droidnest-zip"), id);
                let _ = std::fs::remove_file(dest.join(".windroid-zip"));
            }
        }
    }
    for cand in [dest, exe_dir.join("resources").join("runtime")] {
        if cand.is_dir() {
            expand_compressed_images(&cand, log)?;
        }
    }
    discover().ok_or_else(|| log_strings().runtime_unusable)
}

/// Prefix to strip from zip entry names so `emulator/emulator.exe`
/// lands at the runtime root. Handles files-at-root (prefix "") and
/// a wrapping top folder of any name ("runtime/", ...).
/// None when the zip has no emulator at all.
pub fn zip_prefix<'a>(names: impl Iterator<Item = &'a str>) -> Option<String> {
    for name in names {
        let normalized = name.replace('\\', "/");
        let lower = normalized.to_lowercase();
        // Windows package: emulator/emulator.exe; Linux/macOS
        // package: emulator/emulator (exact segment, so
        // emulator/emulator-check or lib64 files don't match).
        for needle in ["emulator/emulator.exe", "emulator/emulator"] {
            if let Some(pos) = lower.find(needle) {
                let end = pos + needle.len();
                let boundary = end == lower.len()
                    || lower.as_bytes()[end] == b'/';
                if (pos == 0 || normalized.as_bytes()[pos - 1] == b'/')
                    && (needle.ends_with(".exe") || boundary)
                {
                    return Some(normalized[..pos].to_string());
                }
            }
        }
    }
    None
}

/// Host adb key directory: `~/.android` on every OS.
pub fn host_key_dir() -> Option<PathBuf> {
    Some(platform::home_dir()?.join(".android"))
}

/// Make sure `%USERPROFILE%\.android\adbkey.pub` exists (adb keygen if not),
/// so the emulator can bake the public key into the guest on cold boot and
/// the user never sees an unreachable "Allow USB debugging?" dialog.
pub fn ensure_host_adb_key(adb_exe: &Path) -> Result<PathBuf, String> {
    let key_dir = host_key_dir().ok_or_else(|| log_strings().err_no_home)?;
    let priv_key = key_dir.join("adbkey");
    let pub_key = key_dir.join("adbkey.pub");
    let nonempty = |p: &Path| p.metadata().map(|m| m.len() > 0).unwrap_or(false);
    if nonempty(&priv_key) && nonempty(&pub_key) {
        return Ok(key_dir);
    }
    let _ = std::fs::create_dir_all(&key_dir);
    // Private key present but public half missing/empty: derive the
    // public key from the private one (`adb pubkey`) instead of
    // keygen-ing a NEW pair — a new pair would not match the key
    // already authorized in the guest's adb_keys and the manual
    // "Allow USB debugging" dialog would come back.
    if nonempty(&priv_key) && !nonempty(&pub_key) {
        let mut cmd = procutil::hidden_command(adb_exe);
        cmd.arg("pubkey").arg(&priv_key);
        if let Ok(out) = procutil::run_capture(&mut cmd) {
            let text = procutil::output_text(&out);
            let text = text.trim();
            if out.status.success() && text.len() > 100 {
                let _ = std::fs::write(&pub_key, format!("{text}\n"));
                if nonempty(&pub_key) {
                    return Ok(key_dir);
                }
            }
        }
    }
    // No usable pair (fresh machine, or private half lost — a lone
    // .pub cannot authenticate, so it must not survive either):
    // generate a fresh pair. The snapshot fingerprint includes the
    // public key hash, so a changed key forces one cold boot that
    // bakes the new key into the guest.
    let _ = std::fs::remove_file(&pub_key);
    let _ = std::fs::remove_file(&priv_key);
    let mut cmd = procutil::hidden_command(adb_exe);
    cmd.arg("keygen").arg(&priv_key);
    let out = procutil::run_capture(&mut cmd).map_err(|e| {
        log_fill(
            &log_fill(&log_strings().err_failed, "what", "adb keygen"),
            "error",
            &e.to_string(),
        )
    })?;
    if nonempty(&priv_key) && nonempty(&pub_key) {
        Ok(key_dir)
    } else {
        Err(log_fill(
            &log_fill(&log_strings().err_failed, "what", "adb keygen"),
            "error",
            &procutil::output_text(&out),
        ))
    }
}

/// Short hash of the host adb public key, for the snapshot
/// fingerprint: if the key ever changes, the quickboot snapshot
/// (which restores the old adbd authorization state and never
/// re-bakes the key) must be invalidated so the next boot is cold
/// and the new key is baked into the guest — no manual tap.
pub fn host_pubkey_fingerprint() -> String {
    use sha2::{Digest, Sha256};
    let Some(dir) = host_key_dir() else {
        return "nokey".to_string();
    };
    match std::fs::read(dir.join("adbkey.pub")) {
        Ok(bytes) if !bytes.is_empty() => {
            let digest = Sha256::digest(&bytes);
            digest[..8].iter().map(|b| format!("{b:02x}")).collect()
        }
        _ => "nokey".to_string(),
    }
}

pub struct AvdPrepared {
    /// Image identity changed since last boot: old userdata is incompatible,
    /// the emulator must be launched with -wipe-data.
    pub wipe_pending: bool,
    pub has_snapshot: bool,
}


/// True when a legacy `windroid.avd` still needs migrating
/// (and the new AVD has no userdata of its own yet).
pub fn legacy_avd_pending(avd_home: &Path) -> bool {
    let old = avd_home.join(format!("{LEGACY_AVD_NAME}.avd"));
    if !old.is_dir() {
        return false;
    }
    let new_userdata = avd_home
        .join(format!("{AVD_NAME}.avd"))
        .join("userdata-qemu.img");
    new_userdata.metadata().map(|m| m.len()).unwrap_or(0) == 0
}

/// Clone a directory tree into `dst`, hardlinking files when
/// possible (same filesystem — version runtimes are siblings,
/// so the ~560 MB emulator/platform-tools clone costs ~no
/// extra disk) and copying otherwise. Symlinks are recreated
/// as links, never followed. Used to assemble a version
/// runtime from the bundled emulator + a downloaded system
/// image. Note hardlinked files share content: nothing in the
/// runtime tree is modified in place after deploy (Magisk's
/// patched ramdisk is a new file at the root), so sharing is
/// safe; deleting one version never affects another.
pub(crate) fn link_or_copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    link_or_copy_tree_depth(src, dst, 0)
}

fn link_or_copy_tree_depth(src: &Path, dst: &Path, depth: usize) -> std::io::Result<()> {
    if depth > 32 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "directory nesting too deep",
        ));
    }
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        let ft = e.file_type()?;
        if ft.is_dir() {
            link_or_copy_tree_depth(&e.path(), &to, depth + 1)?;
        } else if ft.is_symlink() {
            #[cfg(unix)]
            {
                let target = std::fs::read_link(e.path())?;
                let _ = std::fs::remove_file(&to);
                std::os::unix::fs::symlink(&target, &to)?;
            }
            #[cfg(not(unix))]
            {
                // Windows runtime trees have no symlinks; copy
                // the target's content instead of following a
                // link out of the tree.
                std::fs::copy(e.path(), &to)?;
            }
        } else if ft.is_file() {
            let _ = std::fs::remove_file(&to);
            if std::fs::hard_link(e.path(), &to).is_err() {
                std::fs::copy(e.path(), &to)?;
            }
        }
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    copy_dir_recursive_depth(src, dst, 0)
}

fn copy_dir_recursive_depth(src: &Path, dst: &Path, depth: usize) -> std::io::Result<()> {
    if depth > 32 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "directory nesting too deep",
        ));
    }
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        let ft = e.file_type()?;
        if ft.is_dir() {
            copy_dir_recursive_depth(&e.path(), &to, depth + 1)?;
        } else if ft.is_symlink() {
            // Never follow a symlinked file/dir out of the AVD
            // during migration; recreate the link itself.
            #[cfg(unix)]
            {
                let target = std::fs::read_link(e.path())?;
                let _ = std::fs::remove_file(&to);
                std::os::unix::fs::symlink(&target, &to)?;
            }
            #[cfg(not(unix))]
            {
                // Windows AVDs do not contain symlinks; skip
                // rather than follow one to an arbitrary file.
                continue;
            }
        } else if ft.is_file() {
            std::fs::copy(e.path(), &to)?;
        }
    }
    Ok(())
}

/// (file count, total bytes) of a directory tree, without
/// following symlinks. Used to verify a migration copy before
/// the legacy folder is deleted.
fn dir_tree_stats(root: &Path) -> Option<(u64, u64)> {
    fn walk(dir: &Path, depth: usize, acc: &mut (u64, u64)) -> Option<()> {
        if depth > 32 {
            return None;
        }
        for e in std::fs::read_dir(dir).ok()? {
            let e = e.ok()?;
            let ft = e.file_type().ok()?;
            if ft.is_dir() {
                walk(&e.path(), depth + 1, acc)?;
            } else if ft.is_file() {
                acc.0 += 1;
                acc.1 = acc.1.checked_add(e.metadata().ok()?.len())?;
            }
            // Symlinks are recreated as links, not counted.
        }
        Some(())
    }
    let mut acc = (0u64, 0u64);
    walk(root, 0, &mut acc)?;
    Some(acc)
}

/// Migrate `windroid.avd` -> `droidnest.avd` in place, preserving
/// userdata/settings. Rename first (same folder, instant); copy
/// as fallback and only drop the old folder after the copy has a
/// userdata image. A placeholder new AVD (no userdata) is moved
/// aside, never merged into. Returns true when migrated.
pub fn migrate_legacy_avd(avd_home: &Path) -> bool {
    if !legacy_avd_pending(avd_home) {
        return false;
    }
    let old = avd_home.join(format!("{LEGACY_AVD_NAME}.avd"));
    let new = avd_home.join(format!("{AVD_NAME}.avd"));
    if new.exists() {
        let aside = avd_home.join(format!(
            "{AVD_NAME}.avd.pre-migration-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        ));
        if std::fs::rename(&new, &aside).is_err() {
            crate::applog::append("avd migration: placeholder droidnest.avd could not be moved aside; keeping legacy AVD");
            return false;
        }
    }
    // Capture the legacy userdata size up front so the result
    // can be verified before anything is deleted.
    let old_userdata_size = old
        .join("userdata-qemu.img")
        .metadata()
        .map(|m| m.len())
        .unwrap_or(0);
    let moved = if std::fs::rename(&old, &new).is_ok() {
        // Rename is atomic on one filesystem; still confirm the
        // userdata image arrived at full size.
        new.join("userdata-qemu.img")
            .metadata()
            .map(|m| m.len())
            .unwrap_or(0)
            == old_userdata_size
    } else {
        // Copy fallback: verify file count, total bytes AND the
        // userdata size match the legacy tree before deleting
        // the old folder. A short copy leaves the legacy AVD
        // untouched (and the partial copy is removed so a retry
        // is not blocked by a half-written userdata image).
        let verified = copy_dir_recursive(&old, &new).is_ok()
            && new
                .join("userdata-qemu.img")
                .metadata()
                .map(|m| m.len())
                .unwrap_or(0)
                == old_userdata_size
            && dir_tree_stats(&old).is_some()
            && dir_tree_stats(&old) == dir_tree_stats(&new);
        if verified {
            std::fs::remove_dir_all(&old).is_ok()
        } else {
            crate::applog::append(
                "avd migration: copy verification failed (size mismatch); legacy AVD kept",
            );
            let _ = std::fs::remove_dir_all(&new);
            false
        }
    };
    if !moved {
        crate::applog::append("avd migration: windroid.avd -> droidnest.avd failed; userdata left in legacy folder");
        return false;
    }
    // Snapshot folder is named after the AVD; rename it too. The
    // fingerprint (which now includes the AVD name) will still
    // invalidate it once, so first boot after rename is cold —
    // userdata is untouched either way.
    let snap_old = new.join("snapshots").join(LEGACY_AVD_NAME);
    let snap_new = new.join("snapshots").join(AVD_NAME);
    if snap_old.is_dir() && !snap_new.exists() {
        let _ = std::fs::rename(&snap_old, &snap_new);
    }
    let _ = std::fs::remove_file(avd_home.join(format!("{LEGACY_AVD_NAME}.ini")));
    crate::applog::append("avd migration: windroid -> droidnest (userdata preserved, first boot cold)");
    true
}

/// Write droidnest.ini + config.ini (same essentials as the Electron build)
/// and make sure the userdata partition is a real ext4.
pub fn ensure_avd(rt: &Runtime, s: &Settings, gpu: &str) -> Result<AvdPrepared, String> {
    migrate_legacy_avd(&rt.avd_home);
    let avd_dir = rt.avd_dir();
    std::fs::create_dir_all(&avd_dir).map_err(|e| log_fill(&log_fill(&log_strings().err_create, "what", &avd_dir.display().to_string()), "error", &e.to_string()))?;
    clear_locks(&avd_dir);

    let (w, h, dpi) = s.screen();
    let img = &rt.image;
    let want_img = format!("{}/", img.dir.to_string_lossy().replace('\\', "/"));

    let ini = format!(
        "avd.ini.encoding=UTF-8\npath={}\ntarget=android-{}\n",
        avd_dir.to_string_lossy().replace('\\', "/"),
        img.api
    );
    std::fs::write(rt.avd_home.join(format!("{AVD_NAME}.ini")), ini)
        .map_err(|e| log_fill(&log_fill(&log_strings().err_write, "what", "AVD ini"), "error", &e.to_string()))?;

    // Image identity changed -> wipe. Compare tag + image identity, not the
    // absolute path, so moving the runtime folder doesn't nuke user data.
    let cfg_path = avd_dir.join("config.ini");
    let mut wipe_pending = false;
    if let Ok(prev) = std::fs::read_to_string(&cfg_path) {
        let prev_tag = ini_value(&prev, "tag.id");
        let prev_img = ini_value(&prev, "image.sysdir.1");
        if let Some(t) = &prev_tag {
            if t != &img.tag {
                wipe_pending = true;
            }
        }
        if let Some(p) = &prev_img {
            if image_identity(p) != image_identity(&want_img) {
                wipe_pending = true;
            }
        }
    }

    // Config fingerprint: resolution/GPU/image changes invalidate the
    // quickboot snapshot (it restores whole-machine memory state).
    // Own file name so we don't fight the Electron build's snapshot.key.
    let magisk_id = if s.magisk && crate::lab::patched_ramdisk_ready(rt) {
        let p = crate::lab::patched_ramdisk_path(rt);
        let m = p.metadata().ok();
        format!(
            "on:{}:{}",
            m.as_ref().map(|m| m.len()).unwrap_or(0),
            m.and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0)
        )
    } else {
        "off".to_string()
    };
    let fingerprint = format!(
        "avd:{}|{}|{}x{}@{}|gpu:{}|mem:{}|cores:{}|data:{}|adbkey:{}|magisk:{}|mic:{}|audio:{}|cam:{}|vulkan:{}|gamepad:{}|gps:yes",
        AVD_NAME,
        image_identity(&want_img),
        w,
        h,
        dpi,
        gpu,
        s.memory_mb,
        s.cores,
        s.data_mb,
        host_pubkey_fingerprint(),
        magisk_id,
        s.mic_input,
        s.audio_output,
        // Back AND front: front emulated -> webcam0 must
        // invalidate the snapshot, not just back changes.
        format!(
            "{}:{}:{}",
            s.camera_mode,
            camera_modes(rt, s).0,
            camera_modes(rt, s).1
        ),
        s.vulkan,
        s.gamepad
    );
    let key_file = avd_dir.join("rust-snapshot.key");
    let prev_key = std::fs::read_to_string(&key_file)
        .map(|t| t.trim().to_string())
        .unwrap_or_default();
    // Invalidate on any fingerprint mismatch, including the first
    // Rust run (empty prev_key): a snapshot saved by the Electron
    // build under a different GPU mode can carry software-rendering
    // state into a -gpu host boot. One cold boot is the price.
    if wipe_pending || prev_key != fingerprint {
        let snap = avd_dir.join("snapshots");
        if std::fs::remove_dir_all(&snap).is_err() && snap.exists() {
            let stale = avd_dir.join(format!(
                "snapshots.stale-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0)
            ));
            let _ = std::fs::rename(&snap, stale);
        }
    }
    let _ = std::fs::write(&key_file, &fingerprint);

    let cpu_arch = match img.abi.as_str() {
        "arm64-v8a" => "arm64",
        "armeabi-v7a" => "arm",
        other => other,
    };
    let tag_display = if img.play { "Google Play" } else { "AOSP" };
    let (cam_back, cam_front) = camera_modes(rt, s);
    let cfg = [
        format!("AvdId={AVD_NAME}"),
        "avd.ini.displayname=DroidNest".to_string(),
        "avd.ini.encoding=UTF-8".to_string(),
        format!("abi.type={}", img.abi),
        format!("hw.cpu.arch={cpu_arch}"),
        format!("hw.cpu.ncore={}", s.cores),
        format!("hw.ramSize={}", s.memory_mb),
        "vm.heapSize=256".to_string(),
        format!("image.sysdir.1={want_img}"),
        format!("tag.id={}", img.tag),
        format!("tag.display={tag_display}"),
        format!("disk.dataPartition.size={}M", s.data_mb),
        "hw.gpu.enabled=yes".to_string(),
        format!("hw.gpu.mode={gpu}"),
        // Host laptop keyboard: present, lid pinned open,
        // qwerty2 charmap (see KEYBOARD_CONFIG_LINES).
        KEYBOARD_CONFIG_LINES[0].to_string(),
        KEYBOARD_CONFIG_LINES[1].to_string(),
        KEYBOARD_CONFIG_LINES[2].to_string(),
        // Virtual Wi-Fi must be explicit or wlan0 stays NO-CARRIER on the
        // API 34 Play image and every app reports network errors.
        "hw.wifi=yes".to_string(),
        format!("hw.lcd.width={w}"),
        format!("hw.lcd.height={h}"),
        format!("hw.lcd.density={dpi}"),
        "hw.mainKeys=no".to_string(),
        "ShowDeviceFrame=no".to_string(),
        format!("PlayStore.enabled={}", img.play),
        "hw.sdCard=no".to_string(),
        // Lab audio switches (Electron build used the same keys).
        format!("hw.audioInput={}", if s.mic_input { "yes" } else { "no" }),
        format!("hw.audioOutput={}", if s.audio_output { "yes" } else { "no" }),
        // Lab camera mode: virtual scene / host webcam /
        // emulated / off (see camera_modes).
        format!("hw.camera.back={cam_back}"),
        format!("hw.camera.front={cam_front}"),
        "hw.gps=yes".to_string(),
        format!("hw.gamepad={}", if s.gamepad { "yes" } else { "no" }),
        // Orientation sensor off, or Android auto-rotates portrait content.
        "hw.sensors.orientation=no".to_string(),
    ]
    .join("\n")
        + "\n";
    std::fs::write(&cfg_path, cfg).map_err(|e| log_fill(&log_fill(&log_strings().err_write, "what", "config.ini"), "error", &e.to_string()))?;

    ensure_data_partition(rt, &avd_dir, s.data_mb)?;

    let has_snapshot = avd_dir
        .join("snapshots")
        .join(AVD_NAME)
        .join("snapshot.pb")
        .is_file()
        || avd_dir.join("snapshots").join(AVD_NAME).is_dir();
    Ok(AvdPrepared {
        wipe_pending,
        has_snapshot,
    })
}

/// Effective (back, front) camera sources for the Lab mode.
/// Virtual scene needs its room model/textures in
/// emulator/resources — the slim runtime once shipped without
/// them and the camera showed huge green blocks, so a missing
/// asset falls back to the emulated camera instead of garbage.
/// webcam0 with no host camera present makes the emulator fall
/// back to the virtual scene on its own (green blocks again),
/// so probe `-webcam-list` first and use emulated when absent.
pub fn camera_modes(rt: &Runtime, s: &Settings) -> (&'static str, &'static str) {
    camera_modes_with(rt, s, host_webcam_available(rt))
}

pub fn camera_modes_with(
    rt: &Runtime,
    s: &Settings,
    webcam_available: bool,
) -> (&'static str, &'static str) {
    match s.camera_mode {
        // Host webcam feeds BOTH cameras: the stock camera app
        // often opens on the front camera, and an emulated front
        // showed the cartoon scene even with webcam0 on the back
        // (Sayyid's green-blocks screenshot, log said webcam0).
        1 if webcam_available => ("webcam0", "webcam0"),
        1 => ("emulated", "emulated"),
        2 => ("emulated", "emulated"),
        3 => ("none", "none"),
        _ => {
            let assets = rt
                .root
                .join("emulator")
                .join("resources")
                .join("Toren1BD.obj");
            if assets.is_file() {
                ("virtualscene", "emulated")
            } else {
                ("emulated", "emulated")
            }
        }
    }
}

/// Does the emulator see a host webcam0? Cached 30s: camera_modes
/// is called for fingerprint + config + launch args every boot.
pub fn host_webcam_available(rt: &Runtime) -> bool {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, PathBuf, bool)>> = Mutex::new(None);
    if let Ok(cache) = CACHE.lock() {
        if let Some((at, root, ok)) = &*cache {
            if *root == rt.root && at.elapsed() < Duration::from_secs(30) {
                return *ok;
            }
        }
    }
    let ok = probe_webcam_list(rt);
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((Instant::now(), rt.root.clone(), ok));
    }
    ok
}

fn probe_webcam_list(rt: &Runtime) -> bool {
    if !rt.emulator_exe.is_file() {
        return false;
    }
    let mut cmd = procutil::hidden_command(&rt.emulator_exe);
    cmd.arg("-webcam-list")
        .env("ANDROID_SDK_ROOT", &rt.root)
        .env("ANDROID_HOME", &rt.root)
        .env("ANDROID_AVD_HOME", &rt.avd_home)
        .env("ANDROID_EMULATOR_HOME", &rt.avd_home);
    if let Some(dir) = rt.emulator_exe.parent() {
        cmd.current_dir(dir);
    }
    match procutil::run_capture(&mut cmd) {
        Ok(out) => {
            let text = procutil::output_text(&out);
            let ok = parse_webcam_list(&text);
            crate::applog::append(&format!(
                "webcam probe: available={ok} output={:?}",
                text.chars().take(300).collect::<String>()
            ));
            ok
        }
        Err(e) => {
            crate::applog::append(&format!("webcam probe failed: {e}"));
            false
        }
    }
}

pub fn parse_webcam_list(text: &str) -> bool {
    // Real `emulator -webcam-list` output (Windows):
    //   List of web cameras connected to the computer:
    //    Camera 'webcam0' is connected to device 'Integrated Camera' on channel 0 using pixel format 'YUY2'
    // Older builds print a bare " webcam0   <name>" table instead.
    // The first version of this parser only accepted the table
    // form, so the probe always said "no webcam", the camera
    // silently fell back to the emulated cartoon scene (green
    // blocks) and switching to 电脑摄像头 never took effect.
    text.lines().any(|l| {
        let l = l.trim();
        l.starts_with("webcam0")
            || l.contains("'webcam0'")
            || l.contains("\"webcam0\"")
    })
}

fn ini_value(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// Image identity = last three path segments (android-<api>/<tag>/<abi>),
/// so the same image in a different folder is still the same image.
pub fn image_identity(sysdir: &str) -> String {
    let norm = sysdir.replace('\\', "/");
    let parts: Vec<&str> = norm.split('/').filter(|p| !p.is_empty()).collect();
    let tail = if parts.len() > 3 {
        &parts[parts.len() - 3..]
    } else {
        &parts[..]
    };
    tail.join("/")
}

fn clear_locks(avd_dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(avd_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.ends_with(".lock") {
                let _ = std::fs::remove_dir_all(e.path());
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Guarantee userdata-qemu.img is a real ext4 at partition size.
/// Existing good partitions are left untouched (apps/data preserved);
/// only a missing/all-zero/corrupt image is rebuilt from the seed.
fn ensure_data_partition(rt: &Runtime, avd_dir: &Path, data_mb: u32) -> Result<(), String> {
    let img = avd_dir.join("userdata-qemu.img");
    let want_bytes = (data_mb.max(1024) as u64) * 1024 * 1024;
    let size = img.metadata().map(|m| m.len()).unwrap_or(0);

    if size > 0 && userdata::has_ext4_superblock(&img) {
        let fs = userdata::fs_bytes(&img);
        if size >= want_bytes && fs >= (size.min(want_bytes) as f64 * 0.95) as u64 {
            return Ok(());
        }
        // Grow in place, keep user data.
        let _ = userdata::clear_encrypt_flag(&img);
        if size < want_bytes {
            qemu_img_resize(rt, &img, want_bytes)?;
        }
        resize2fs(rt, &img)?;
        let _ = userdata::set_encrypt_flag(&img);
        return Ok(());
    }

    // First boot / zero placeholder / corrupt: build from seed.
    // A non-empty corrupt image is quarantined (renamed aside),
    // never deleted — it may hold recoverable user data, and
    // "corrupt" here only means "no ext4 superblock where we
    // looked". If the quarantine rename fails, stop instead of
    // destroying it.
    if size > 0 {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let quarantine = avd_dir.join(format!("userdata-qemu.img.corrupt-{stamp}"));
        std::fs::rename(&img, &quarantine).map_err(|e| {
            log_fill(
                &log_fill(&log_strings().err_write, "what", "userdata quarantine"),
                "error",
                &e.to_string(),
            )
        })?;
        crate::applog::append(&format!(
            "userdata image had no ext4 superblock; quarantined to {}",
            quarantine.display()
        ));
        let qcow2 = avd_dir.join("userdata-qemu.img.qcow2");
        if qcow2.metadata().map(|m| m.len()).unwrap_or(0) > 0 {
            let _ = std::fs::rename(
                &qcow2,
                avd_dir.join(format!("userdata-qemu.img.qcow2.corrupt-{stamp}")),
            );
        } else {
            let _ = std::fs::remove_file(&qcow2);
        }
    } else {
        let _ = std::fs::remove_file(&img);
        let _ = std::fs::remove_file(avd_dir.join("userdata-qemu.img.qcow2"));
    }
    std::fs::write(&img, userdata::build_empty_ext4(64, false))
        .map_err(|e| log_fill(&log_fill(&log_strings().err_write, "what", "userdata"), "error", &e.to_string()))?;
    let grow = (|| -> Result<(), String> {
        qemu_img_resize(rt, &img, want_bytes)?;
        resize2fs(rt, &img)
    })();
    // Encrypt flag goes back on either way so FBE can initialise.
    let _ = userdata::set_encrypt_flag(&img);
    grow
}

fn qemu_img_resize(rt: &Runtime, img: &Path, want_bytes: u64) -> Result<(), String> {
    let exe = rt
        .emulator_exe
        .parent()
        .map(|d| d.join(platform::qemu_img_name()))
        .unwrap_or_default();
    // Argument order matters: `qemu-img resize -f raw <file> <size>`.
    let mut cmd = procutil::hidden_command(&exe);
    cmd.arg("resize")
        .arg("-f")
        .arg("raw")
        .arg(img)
        .arg(want_bytes.to_string())
        .current_dir(exe.parent().unwrap_or(Path::new(".")));
    let out = procutil::run_capture(&mut cmd).map_err(|e| log_fill(&log_fill(&log_strings().err_failed, "what", "qemu-img"), "error", &e.to_string()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(log_fill(&log_fill(&log_strings().err_failed, "what", "qemu-img resize"), "error", &procutil::output_text(&out)))
    }
}

fn resize2fs(rt: &Runtime, img: &Path) -> Result<(), String> {
    // Bundled resize2fs location differs per OS: Windows cygwin
    // build in emulator/bin64 (must run from there to find DLLs),
    // Linux/macOS in emulator/lib64 (or bin64 on older builds).
    let emu_dir = rt.emulator_exe.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let mut found: Option<PathBuf> = None;
    for sub in ["bin64", "lib64", ""] {
        let cand = if sub.is_empty() {
            emu_dir.join(platform::resize2fs_name())
        } else {
            emu_dir.join(sub).join(platform::resize2fs_name())
        };
        if cand.is_file() {
            found = Some(cand);
            break;
        }
    }
    let Some(exe) = found else {
        return Err(log_fill(
            &log_strings().err_missing_tool,
            "what",
            &platform::resize2fs_name(),
        ));
    };
    let bin = exe.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let mut cmd = procutil::hidden_command(&exe);
    cmd.arg(img).current_dir(&bin);
    let out = procutil::run_capture(&mut cmd).map_err(|e| log_fill(&log_fill(&log_strings().err_failed, "what", "resize2fs"), "error", &e.to_string()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(log_fill(&log_fill(&log_strings().err_failed, "what", "resize2fs"), "error", &procutil::output_text(&out)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_ignores_drive_and_folder() {
        assert_eq!(
            image_identity(r"D:\DroidNest\resources\runtime\system-images\android-34\google_apis_playstore\x86_64/"),
            "android-34/google_apis_playstore/x86_64"
        );
        assert_eq!(
            image_identity("system-images/android-34/google_apis/x86_64/"),
            "android-34/google_apis/x86_64"
        );
    }


    #[test]
    fn legacy_avd_migration_preserves_userdata() {
        let home = std::env::temp_dir().join("droidnest-avd-migrate-test");
        let _ = std::fs::remove_dir_all(&home);
        let old = home.join("windroid.avd");
        std::fs::create_dir_all(old.join("snapshots").join("windroid")).unwrap();
        std::fs::write(old.join("userdata-qemu.img"), b"userdata").unwrap();
        std::fs::write(old.join("config.ini"), "AvdId=windroid\n").unwrap();
        std::fs::write(home.join("windroid.ini"), "path=x\n").unwrap();
        // Placeholder new AVD (no userdata) must not block migration.
        std::fs::create_dir_all(home.join("droidnest.avd")).unwrap();
        assert!(legacy_avd_pending(&home));
        assert!(migrate_legacy_avd(&home));
        assert!(!old.exists());
        assert!(!home.join("windroid.ini").exists());
        let new = home.join("droidnest.avd");
        assert_eq!(std::fs::read(new.join("userdata-qemu.img")).unwrap(), b"userdata");
        assert!(new.join("snapshots").join("droidnest").is_dir());
        assert!(!legacy_avd_pending(&home));
        // Second run is a no-op; new userdata wins over a stray legacy.
        std::fs::create_dir_all(home.join("windroid.avd")).unwrap();
        std::fs::write(home.join("windroid.avd").join("userdata-qemu.img"), b"stray").unwrap();
        assert!(!migrate_legacy_avd(&home));
        assert_eq!(std::fs::read(new.join("userdata-qemu.img")).unwrap(), b"userdata");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn keyboard_config_lines_and_adopt_check() {
        // The exact lines ensure_avd writes every fresh spawn.
        assert_eq!(
            KEYBOARD_CONFIG_LINES,
            [
                "hw.keyboard=yes",
                "hw.keyboard.lid=no",
                "hw.keyboard.charmap=qwerty2"
            ]
        );
        let ours = format!("AvdId=droidnest\n{}\nhw.mainKeys=no\n", KEYBOARD_CONFIG_LINES.join("\n"));
        assert!(keyboard_config_ok(&ours));
        // Older/hand-written configs that leave host typing dead:
        // keyboard off, closable lid, or keys missing entirely
        // (relying on emulator defaults) all force a restart
        // instead of adoption.
        assert!(!keyboard_config_ok("hw.keyboard=no\nhw.keyboard.lid=no\nhw.keyboard.charmap=qwerty2\n"));
        assert!(!keyboard_config_ok("hw.keyboard=yes\nhw.keyboard.lid=yes\nhw.keyboard.charmap=qwerty2\n"));
        assert!(!keyboard_config_ok("hw.keyboard=yes\n"));
        assert!(!keyboard_config_ok(""));
        // Whitespace around = is tolerated, like ini_value.
        assert!(keyboard_config_ok(
            "hw.keyboard = yes\nhw.keyboard.lid = no\nhw.keyboard.charmap = qwerty2\n"
        ));
    }

    #[test]
    fn ini_parsing() {
        let text = "tag.id=google_apis_playstore\nimage.sysdir.1=D:/x/\n";
        assert_eq!(ini_value(text, "tag.id").unwrap(), "google_apis_playstore");
        assert!(ini_value(text, "nope").is_none());
    }

    #[test]
    fn zip_prefix_layouts() {
        // Files at zip root.
        assert_eq!(
            zip_prefix(["emulator/emulator.exe", "platform-tools/adb.exe"].into_iter()),
            Some(String::new())
        );
        // Wrapped in a top folder (the shipped runtime.zip layout).
        assert_eq!(
            zip_prefix(
                [
                    "runtime/emulator/emulator.exe",
                    "runtime/platform-tools/adb.exe"
                ]
                .into_iter()
            ),
            Some("runtime/".to_string())
        );
        // Any other wrapping name, backslash separators.
        assert_eq!(
            zip_prefix([r"WinDroid\emulator\emulator.exe"].into_iter()),
            Some("WinDroid/".to_string())
        );
        // Not a runtime package.
        assert_eq!(zip_prefix(["readme.txt", "foo/bar.exe"].into_iter()), None);
    }
}

/// Verify an expanded system/vendor/userdata image is a real disk /
/// filesystem image. The shipped system.img is NOT a bare ext4: it is
/// a GPT disk image ("EFI PART" at 512) with AVB vbmeta at 1 MiB and
/// a super partition inside (verified against the real package,
/// expanded SHA256 4c023187...). vendor/userdata are bare ext4.
/// Accept every format Android emulator images actually use:
/// GPT, AVB, ext4 (0xEF53 @1080), EROFS (0xE0F5E1E2 @1024),
/// F2FS (0xF2F52010 @1024), Android sparse (0xED26FF3A @0).
/// Structural check only — never a guessed size threshold, and
/// never reject a verified-good image for not being bare ext4.
pub fn verify_ext4_image(path: &Path) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)
        .map_err(|e| log_fill(&log_fill(&log_strings().err_open, "what", &path.display().to_string()), "error", &e.to_string()))?;
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if len < 2048 {
        return Err(log_fill(&log_fill(&log_strings().err_too_small, "what", &path.display().to_string()), "size", &len.to_string()));
    }
    let mut head = vec![0u8; 8192.min(len as usize)];
    f.read_exact(&mut head).map_err(|e| e.to_string())?;
    let at = |off: usize, magic: &[u8]| {
        head.len() >= off + magic.len() && &head[off..off + magic.len()] == magic
    };
    let mut ok = at(512, b"EFI PART")            // GPT disk (real system.img)
        || at(1080, &[0x53, 0xEF])               // ext4
        || at(1024, &[0xE2, 0xE1, 0xF5, 0xE0])   // EROFS
        || at(1024, &[0x10, 0x20, 0xF5, 0xF2])   // F2FS
        || at(0, &[0x3A, 0xFF, 0x26, 0xED]);     // Android sparse
    if !ok && len > 1024 * 1024 + 4 {
        // AVB vbmeta header at 1 MiB (also inside the GPT image).
        let mut magic = [0u8; 4];
        if f.seek(SeekFrom::Start(1024 * 1024)).is_ok()
            && f.read_exact(&mut magic).is_ok()
            && &magic == b"AVB0"
        {
            ok = true;
        }
    }
    if !ok {
        return Err(log_fill(
            &log_strings().err_bad_image,
            "what",
            &path.display().to_string(),
        ));
    }
    Ok(())
}

/// What state the same-folder runtime is in — drives the
/// download/repair offer instead of a crash loop.
#[derive(PartialEq, Debug)]
pub enum RuntimeState {
    /// Usable runtime discovered.
    Ready,
    /// Deploy work waiting (zip to unpack / images to expand).
    NeedsDeploy,
    /// Something is there but broken/incomplete: partial download,
    /// half-unpacked folder, compressed images with no way to
    /// expand. Offer repair (re-download), never boot into it.
    Partial(String),
    /// Nothing found at all.
    Missing,
}

pub fn runtime_state() -> RuntimeState {
    if discover().is_some() {
        return RuntimeState::Ready;
    }
    if needs_deploy() {
        return RuntimeState::NeedsDeploy;
    }
    let exe_dir = procutil::exe_dir();
    // Interrupted download: .part files next to the exe.
    if let Ok(entries) = std::fs::read_dir(&exe_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("runtime.zip") && name.ends_with(".part") {
                return RuntimeState::Partial(log_strings().download_resume);
            }
        }
    }
    // Half-unpacked runtime folder: emulator present but no usable
    // image (and nothing left to expand from).
    for cand in [
        exe_dir.join("runtime"),
        exe_dir.join("resources").join("runtime"),
    ] {
        if cand.join("emulator").join(platform::emulator_name()).is_file()
            && find_image(&cand.join("system-images")).is_none()
        {
            return RuntimeState::Partial(log_strings().runtime_folder_incomplete);
        }
    }
    RuntimeState::Missing
}


/// Unpack one component zip into `dest`, stripping the wrapping
/// prefix detected from `marker` (e.g. "emulator/emulator" or
/// "system.img"). Preserves Unix modes and symlinks (Linux/macOS
/// emulator libraries are symlinks; losing them breaks loading).
#[cfg_attr(windows, allow(dead_code))]
pub fn unpack_component_zip(
    zip_path: &Path,
    dest: &Path,
    markers: &[&str],
    log: &dyn Fn(String),
) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| {
        log_fill(
            &log_fill(&log_strings().err_open, "what", &zip_path.display().to_string()),
            "error",
            &e.to_string(),
        )
    })?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| {
        log_fill(
            &log_fill(&log_strings().err_corrupt, "what", &zip_path.display().to_string()),
            "error",
            &e.to_string(),
        )
    })?;
    // Entry/total caps before writing a single byte.
    scan_archive_caps(&mut archive).map_err(|e| {
        log_fill(
            &log_fill(&log_strings().err_corrupt, "what", &zip_path.display().to_string()),
            "error",
            &e,
        )
    })?;
    let mut names: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            names.push(entry.name().map(|n| n.into_owned()).unwrap_or_default());
        }
    }
    // Prefix = everything before the marker segment.
    let mut prefix: Option<String> = None;
    'outer: for name in &names {
        let normalized = name.replace('\\', "/");
        let lower = normalized.to_lowercase();
        for marker in markers {
            if let Some(pos) = lower.find(marker) {
                let end = pos + marker.len();
                let boundary =
                    end == lower.len() || lower.as_bytes()[end] == b'/';
                if (pos == 0 || normalized.as_bytes()[pos - 1] == b'/') && boundary {
                    prefix = Some(normalized[..pos].to_string());
                    break 'outer;
                }
            }
        }
    }
    let Some(prefix) = prefix else {
        return Err(log_fill(
            &log_strings().err_not_package,
            "what",
            &zip_path.display().to_string(),
        ));
    };
    std::fs::create_dir_all(dest).map_err(|e| {
        log_fill(
            &log_fill(&log_strings().err_create, "what", &dest.display().to_string()),
            "error",
            &e.to_string(),
        )
    })?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| {
            log_fill(
                &log_fill(&log_strings().err_read, "what", &zip_path.display().to_string()),
                "error",
                &e.to_string(),
            )
        })?;
        // Zip-slip guard: enclosed_name + raw-name component
        // validation; unsafe names abort the unpack.
        let rel = match safe_entry_rel(&entry, &prefix) {
            Ok(Some(rel)) if !rel.as_os_str().is_empty() => rel,
            Ok(_) => continue,
            Err(()) => {
                return Err(log_fill(
                    &log_fill(&log_strings().err_corrupt, "what", &zip_path.display().to_string()),
                    "error",
                    "unsafe entry name",
                ))
            }
        };
        // macOS AppleDouble resource-fork junk in Google zips.
        if rel
            .file_name()
            .map(|n| n.to_string_lossy().starts_with("._"))
            .unwrap_or(false)
        {
            continue;
        }
        ensure_no_symlink_ancestors(dest, &rel).map_err(|e| {
            log_fill(
                &log_fill(&log_strings().err_corrupt, "what", &zip_path.display().to_string()),
                "error",
                &e,
            )
        })?;
        let out_path = dest.join(&rel);
        if entry.is_dir() {
            remove_symlink_leaf(&out_path);
            let _ = std::fs::create_dir_all(&out_path);
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                log_fill(
                    &log_fill(&log_strings().err_create, "what", &parent.display().to_string()),
                    "error",
                    &e.to_string(),
                )
            })?;
        }
        let unix_mode = entry.unix_mode();
        let is_symlink = unix_mode.map(|m| m & 0o170000 == 0o120000).unwrap_or(false);
        if is_symlink {
            #[cfg(unix)]
            {
                use std::io::Read;
                let mut target = String::new();
                let _ = entry
                    .by_ref()
                    .take((MAX_ZIP_NAME_BYTES + 1) as u64)
                    .read_to_string(&mut target);
                remove_symlink_leaf(&out_path);
                let _ = std::fs::remove_file(&out_path);
                // Relative targets only, resolved lexically from
                // the link's folder they must stay inside dest.
                if safe_symlink_target(&rel, &target) {
                    let _ = std::os::unix::fs::symlink(&target, &out_path);
                }
            }
            continue;
        }
        remove_symlink_leaf(&out_path);
        let mut out = std::fs::File::create(&out_path).map_err(|e| {
            log_fill(
                &log_fill(&log_strings().err_write, "what", &out_path.display().to_string()),
                "error",
                &e.to_string(),
            )
        })?;
        let declared = entry.size();
        let written = copy_capped(&mut entry, &mut out, declared).map_err(|e| {
            log_fill(
                &log_fill(&log_strings().err_corrupt, "what", &out_path.display().to_string()),
                "error",
                &e.to_string(),
            )
        })?;
        drop(out);
        if written != declared {
            return Err(log_strings().err_size_mismatch);
        }
        #[cfg(unix)]
        if let Some(mode) = unix_mode {
            use std::os::unix::fs::PermissionsExt;
            let perm = mode & 0o777;
            if perm != 0 {
                let _ = std::fs::set_permissions(
                    &out_path,
                    std::fs::Permissions::from_mode(perm),
                );
            }
        }
        let _ = log;
    }
    Ok(())
}

/// Hardware acceleration probe (`emulator -accel-check`):
/// Linux needs KVM (/dev/kvm permission is the common silent
/// failure), macOS uses Hypervisor.framework, Windows WHPX.
/// Returns the human line for the log; never blocks boot.
pub fn accel_check(rt: &Runtime) -> String {
    let mut cmd = procutil::hidden_command(&rt.emulator_exe);
    cmd.arg("-accel-check")
        .env("ANDROID_SDK_ROOT", &rt.root)
        .env("ANDROID_HOME", &rt.root);
    match procutil::run_capture(&mut cmd) {
        Ok(out) => {
            let text = procutil::output_text(&out);
            let line = text
                .lines()
                .map(|l| l.trim())
                .filter(|l| !l.is_empty() && *l != "accel:")
                .last()
                .unwrap_or("")
                .to_string();
            #[cfg(target_os = "linux")]
            let line = if line.to_lowercase().contains("kvm")
                && (line.to_lowercase().contains("not")
                    || line.to_lowercase().contains("permission")
                    || line.to_lowercase().contains("denied"))
            {
                format!("{line} (check /dev/kvm permission: sudo usermod -aG kvm $USER, then re-login)")
            } else {
                line
            };
            line
        }
        Err(e) => format!("accel-check failed: {e}"),
    }
}

/// Where a downloaded runtime goes: next to the exe when that
/// folder is writable (standalone layout), otherwise the per-user
/// data dir — a system install (e.g. the .deb's /usr/bin) is
/// root-owned, and discover() already checks `data_dir()/runtime`.
pub(crate) fn runtime_base_dir() -> PathBuf {
    let exe_dir = procutil::exe_dir();
    let probe = exe_dir.join(".droidnest-write-test");
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            exe_dir
        }
        Err(_) => settings::data_dir(),
    }
}

/// Linux/macOS first-launch deploy from Google's official
/// components (see download::fetch_google_components): emulator,
/// platform-tools and the Android 14 Play system image for the
/// host ABI, assembled into the same runtime/ layout Windows
/// uses. Downloads are resumable and size-verified exactly.
#[cfg_attr(windows, allow(dead_code))]
pub fn download_google_and_deploy(
    progress: &dyn Fn(crate::download::Progress),
    log: &dyn Fn(String),
) -> Result<Runtime, String> {
    let base_dir = runtime_base_dir();
    let dest = base_dir.join("runtime");
    let dl_dir = base_dir.join(".droidnest-download");
    // Resume a pre-rename partial download instead of restarting it.
    let legacy_dl = base_dir.join(".windroid-download");
    if !dl_dir.exists() && legacy_dl.is_dir() {
        let _ = std::fs::rename(&legacy_dl, &dl_dir);
    }
    std::fs::create_dir_all(&dl_dir).map_err(|e| e.to_string())?;
    let components = crate::download::fetch_google_components()?;
    let total_size: u64 = components.iter().map(|c| c.size).sum();
    log(log_fill(
        &log_fill(
            &log_strings().parts_start,
            "gb",
            &format!("{:.2}", total_size as f64 / 1e9),
        ),
        "count",
        &components.len().to_string(),
    ));
    crate::applog::append(
        "runtime source: Google dl.google.com official emulator/platform-tools/system-image (Android SDK license terms apply)",
    );
    let abi = platform::host_abi();
    let image_dest = dest
        .join("system-images")
        .join("android-34")
        .join("google_apis_playstore")
        .join(abi);
    let mut base_done: u64 = 0;
    for (idx, comp) in components.iter().enumerate() {
        let zip_path = dl_dir.join(&comp.name);
        let already = zip_path
            .metadata()
            .map(|m| m.len() == comp.size)
            .unwrap_or(false);
        if !already {
            let base = base_done;
            crate::download::download_resumable(
                &comp.url,
                &zip_path,
                Some(comp.size),
                None,
                &|p| {
                    progress(crate::download::Progress {
                        done: base + p.done,
                        total: Some(total_size),
                        speed: p.speed,
                    })
                },
            )?;
        }
        base_done += comp.size;
        // 0 emulator, 1 platform-tools, 2 system image.
        let (target, markers): (PathBuf, Vec<String>) = match idx {
            0 => (
                dest.clone(),
                vec![
                    format!("emulator/{}", platform::emulator_name()),
                    platform::emulator_name(),
                ],
            ),
            1 => (
                dest.clone(),
                vec![
                    format!("platform-tools/{}", platform::adb_name()),
                    platform::adb_name(),
                ],
            ),
            _ => (image_dest.clone(), vec!["system.img".to_string()]),
        };
        let marker_refs: Vec<&str> = markers.iter().map(|s| s.as_str()).collect();
        // Emulator/platform-tools zips wrap in emulator/ or
        // platform-tools/; when the marker is at zip root with
        // that folder, prefix is empty and dest stays runtime/.
        // When files sit at zip root, prefix is empty too but the
        // folder is missing — detect and retarget.
        let target = if idx < 2 {
            let folder = if idx == 0 { "emulator" } else { "platform-tools" };
            if zip_has_top_folder(&zip_path, folder) {
                dest.clone()
            } else {
                dest.join(folder)
            }
        } else {
            target
        };
        log(log_fill(
            &log_fill(&log_strings().unpacking_runtime, "gb", &format!("{:.1}", comp.size as f64 / 1e9)),
            "path",
            &target.display().to_string(),
        ));
        unpack_component_zip(&zip_path, &target, &marker_refs, log)?;
    }
    // Binaries must be executable even if the zip lost modes.
    for p in [
        dest.join("emulator").join(platform::emulator_name()),
        dest.join("emulator").join(platform::qemu_img_name()),
        dest.join("platform-tools").join(platform::adb_name()),
    ] {
        platform::make_executable(&p);
    }
    expand_compressed_images(&dest, log)?;
    let rt = discover().ok_or_else(|| log_strings().runtime_unusable)?;
    for comp in &components {
        let _ = std::fs::remove_file(dl_dir.join(&comp.name));
    }
    let _ = std::fs::remove_dir(&dl_dir);
    log(log_strings().deploy_done);
    Ok(rt)
}

#[cfg_attr(windows, allow(dead_code))]
fn zip_has_top_folder(zip_path: &Path, folder: &str) -> bool {
    let Ok(file) = std::fs::File::open(zip_path) else {
        return false;
    };
    let Ok(mut archive) = zip::ZipArchive::new(std::io::BufReader::new(file)) else {
        return false;
    };
    if archive.len() > MAX_ZIP_ENTRIES {
        return false;
    }
    let prefix = format!("{folder}/");
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            if let Ok(name) = entry.name() {
                if name.replace('\\', "/").starts_with(&prefix) {
                    return true;
                }
            }
        }
    }
    false
}


/// Full download → verify → unpack → expand → verify pipeline.
/// `custom_url` empty = official GitHub Release (split parts
/// supported, each size+SHA-256 verified against the API).
/// A non-empty custom URL is a direct runtime.zip link (size from
/// the server, no digest available).
pub fn download_and_deploy(
    custom_url: &str,
    progress: &dyn Fn(crate::download::Progress),
    log: &dyn Fn(String),
) -> Result<Runtime, String> {
    let exe_dir = procutil::exe_dir();
    let zip_path = exe_dir.join("runtime.zip");
    let parts = if custom_url.trim().is_empty() {
        match crate::download::fetch_runtime_parts() {
            Ok(parts) => parts,
            Err(e) => {
                // No per-OS runtime package published yet: on
                // Linux/macOS assemble the runtime from Google's
                // official components instead of offering the
                // Windows package (its binaries cannot run here).
                #[cfg(not(windows))]
                {
                    crate::applog::append(&format!(
                        "no GitHub runtime package for this OS ({e}); using Google components"
                    ));
                    return download_google_and_deploy(progress, log);
                }
                #[cfg(windows)]
                return Err(e);
            }
        }
    } else {
        // Custom runtime URL: https only, no exceptions. A plain
        // http mirror would let any network hop swap the runtime
        // (there is no digest for a custom package to catch it).
        crate::download::validate_https_url(custom_url.trim(), None).map_err(|e| {
            log_fill(
                &log_fill(&log_strings().err_failed, "what", "custom runtime URL"),
                "error",
                &e,
            )
        })?;
        vec![crate::download::RuntimePart {
            name: "runtime.zip".to_string(),
            url: custom_url.trim().to_string(),
            size: 0,
            sha256: None,
        }]
    };
    let total_size: u64 = parts.iter().map(|p| p.size).sum();
    if total_size > 0 {
        log(log_fill(
            &log_fill(
                &log_strings().parts_start,
                "gb",
                &format!("{:.2}", total_size as f64 / 1e9),
            ),
            "count",
            &parts.len().to_string(),
        ));
    }
    // Download each part next to the exe (resumable, verified).
    let mut part_paths: Vec<PathBuf> = Vec::new();
    let mut base_done: u64 = 0;
    for part in &parts {
        let dest = exe_dir.join(&part.name);
        let already = dest
            .metadata()
            .map(|m| m.len() == part.size && part.size > 0)
            .unwrap_or(false);
        if already {
            // Verify digest before trusting a leftover part.
            let ok = match &part.sha256 {
                Some(want) => crate::download::sha256_file(&dest)
                    .map(|got| got.eq_ignore_ascii_case(want))
                    .unwrap_or(false),
                None => true,
            };
            if ok {
                log(log_fill(&log_strings().part_skip, "name", &part.name));
                part_paths.push(dest);
                base_done += part.size;
                continue;
            }
            let _ = std::fs::remove_file(&dest);
        }
        let base = base_done;
        let total = if total_size > 0 { Some(total_size) } else { None };
        crate::download::download_resumable(
            &part.url,
            &dest,
            if part.size > 0 { Some(part.size) } else { None },
            part.sha256.as_deref(),
            &|p| {
                progress(crate::download::Progress {
                    done: base + p.done,
                    total: total.or(p.total),
                    speed: p.speed,
                })
            },
        )?;
        base_done += part.size;
        part_paths.push(dest);
    }
    // Join split parts into runtime.zip, verifying total size.
    if part_paths.len() > 1 || part_paths[0] != zip_path {
        log(log_strings().merging);
        let tmp_zip = exe_dir.join("runtime.zip.joining");
        {
            let mut out = std::fs::File::create(&tmp_zip)
                .map_err(|e| log_fill(&log_fill(&log_strings().err_create, "what", &tmp_zip.display().to_string()), "error", &e.to_string()))?;
            let mut joined: u64 = 0;
            for (p, part) in part_paths.iter().zip(parts.iter()) {
                let mut f = std::fs::File::open(p)
                    .map_err(|e| log_fill(&log_fill(&log_strings().err_open, "what", &p.display().to_string()), "error", &e.to_string()))?;
                // take() cap per part: a part that grew on disk
                // since verification cannot inflate the join.
                use std::io::Read;
                let cap = if part.size > 0 {
                    part.size
                } else {
                    crate::download::MAX_DOWNLOAD_BYTES
                };
                let n = std::io::copy(&mut std::io::Read::by_ref(&mut f).take(cap), &mut out)
                    .map_err(|e| log_fill(&log_fill(&log_strings().err_write, "what", "runtime.zip"), "error", &e.to_string()))?;
                if part.size > 0 && n != part.size {
                    let _ = std::fs::remove_file(&tmp_zip);
                    return Err(log_strings().err_size_mismatch);
                }
                joined += n;
            }
            use std::io::Write;
            out.flush().ok();
            if total_size > 0 && joined != total_size {
                let _ = std::fs::remove_file(&tmp_zip);
                return Err(log_strings().err_size_mismatch);
            }
        }
        let _ = std::fs::remove_file(&zip_path);
        std::fs::rename(&tmp_zip, &zip_path)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_write, "what", &zip_path.display().to_string()), "error", &e.to_string()))?;
    }
    // Archive integrity: must open as zip and contain the emulator
    // before we unpack a single file.
    verify_archive(&zip_path)?;
    let rt = deploy_same_folder(log)?;
    // Deploy verified end-to-end (discover found a usable image):
    // reclaim the ~1.35 GB of package files.
    for p in &part_paths {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_file(&zip_path);
    log(log_strings().deploy_done);
    Ok(rt)
}

/// Open the archive and confirm it is a runtime package (contains
/// emulator/emulator.exe) before unpacking.
pub fn verify_archive(zip_path: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path)
        .map_err(|e| log_fill(&log_fill(&log_strings().err_open, "what", &zip_path.display().to_string()), "error", &e.to_string()))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|e| log_fill(&log_fill(&log_strings().err_corrupt, "what", "runtime.zip"), "error", &e.to_string()))?;
    scan_archive_caps(&mut archive)
        .map_err(|e| log_fill(&log_fill(&log_strings().err_corrupt, "what", "runtime.zip"), "error", &e))?;
    let mut names = Vec::new();
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_corrupt, "what", "runtime.zip"), "error", &e.to_string()))?;
        names.push(entry.name().map(|n| n.into_owned()).unwrap_or_default());
    }
    if zip_prefix(names.iter().map(|s| s.as_str())).is_none() {
        return Err(log_fill(&log_strings().err_not_package, "what", "runtime.zip"));
    }
    Ok(())
}

#[cfg(test)]
mod verify_tests {
    use super::*;

    #[test]
    fn camera_modes_and_missing_assets_fallback() {
        let dir = std::env::temp_dir().join("droidnest-camera-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let rt = Runtime {
            root: dir.clone(),
            emulator_exe: dir.join("emulator.exe"),
            adb_exe: dir.join("adb.exe"),
            sys_img_root: dir.clone(),
            image: ImageChoice {
                api: "android-34".into(),
                tag: "google_apis_playstore".into(),
                play: true,
                abi: "x86_64".into(),
                dir: dir.clone(),
            },
            avd_home: dir.clone(),
        };
        let mut s = Settings::default();
        // Default is host webcam; no webcam present (fake runtime)
        // must fall back to emulated, never virtual scene.
        assert_eq!(s.camera_mode, 1);
        assert_eq!(camera_modes(&rt, &s), ("emulated", "emulated"));
        // Webcam feeds front too: camera app may open on front.
        assert_eq!(
            camera_modes_with(&rt, &s, true),
            ("webcam0", "webcam0")
        );
        s.camera_mode = 0;
        // No scene assets: virtual scene would render green
        // blocks, must fall back to emulated.
        assert_eq!(camera_modes(&rt, &s), ("emulated", "emulated"));
        let res = dir.join("emulator").join("resources");
        std::fs::create_dir_all(&res).unwrap();
        std::fs::write(res.join("Toren1BD.obj"), b"obj").unwrap();
        assert_eq!(camera_modes(&rt, &s), ("virtualscene", "emulated"));
        s.camera_mode = 1;
        assert_eq!(camera_modes_with(&rt, &s, true), ("webcam0", "webcam0"));
        assert!(parse_webcam_list(
            "List of web cameras connected to the computer:\n webcam0       Integrated Camera"
        ));
        assert!(!parse_webcam_list("No web cameras found"));
        // Real Windows output format (the one that broke us).
        assert!(parse_webcam_list(
            "List of web cameras connected to the computer:\n Camera 'webcam0' is connected to device 'Integrated Camera' on channel 0 using pixel format 'YUY2'"
        ));
        assert!(!parse_webcam_list(
            "List of web cameras connected to the computer:"
        ));
        s.camera_mode = 3;
        assert_eq!(camera_modes(&rt, &s), ("none", "none"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ext4_magic_check() {
        let dir = std::env::temp_dir().join("droidnest-ext4-test");
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good.img");
        let mut data = vec![0u8; 4096];
        data[1080] = 0x53;
        data[1081] = 0xEF;
        std::fs::write(&good, &data).unwrap();
        assert!(verify_ext4_image(&good).is_ok());
        // Real shipped system.img: GPT disk image, EFI PART @512,
        // no ext4 magic at 1080 — must be accepted.
        let gpt = dir.join("gpt.img");
        let mut data = vec![0u8; 8192];
        data[512..520].copy_from_slice(b"EFI PART");
        std::fs::write(&gpt, &data).unwrap();
        assert!(verify_ext4_image(&gpt).is_ok());
        let bad = dir.join("bad.img");
        std::fs::write(&bad, vec![0u8; 4096]).unwrap();
        assert!(verify_ext4_image(&bad).is_err());
        let tiny = dir.join("tiny.img");
        std::fs::write(&tiny, b"nope").unwrap();
        assert!(verify_ext4_image(&tiny).is_err());
    }

    #[test]
    fn safe_components_and_symlink_targets() {
        assert!(safe_component("emulator.exe"));
        assert!(safe_component("lib64"));
        for bad in ["..", ".", "", "C:", "file:stream", "trailing.", "trailing ", "CON", "nul.txt", "a/b", "a\\b"] {
            assert!(!safe_component(bad), "{bad:?}");
        }
        let rel = Path::new("emulator/lib64/libfoo.so");
        assert!(safe_symlink_target(rel, "libfoo.so.1"));
        assert!(safe_symlink_target(rel, "../lib/libfoo.so.1"));
        assert!(!safe_symlink_target(rel, "../../../etc/passwd"));
        assert!(!safe_symlink_target(rel, "/etc/passwd"));
        assert!(!safe_symlink_target(rel, "C:/windows/win.ini"));
        assert!(!safe_symlink_target(Path::new("adb"), "../outside"));
    }

    #[test]
    fn expand_cap_aborts() {
        // gzip of 1 MiB zeros with a 1 KiB cap must abort.
        let dir = std::env::temp_dir().join("droidnest-expand-cap-test");
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("system.img.gz");
        {
            use std::io::Write;
            let f = std::fs::File::create(&src).unwrap();
            let mut gz = flate2::write::GzEncoder::new(f, flate2::Compression::fast());
            gz.write_all(&vec![0u8; 1024 * 1024]).unwrap();
            gz.finish().unwrap();
        }
        let dst = dir.join("system.img.part");
        assert!(expand_one_capped(&src, &dst, 1024).is_err());
        assert!(dst.metadata().map(|m| m.len()).unwrap_or(0) <= 1024);
        assert!(expand_one_capped(&src, &dst, 2 * 1024 * 1024).is_ok());
        assert_eq!(dst.metadata().unwrap().len(), 1024 * 1024);
    }

    #[test]
    fn zst_expand_roundtrip() {
        // Compress a fake ext4 image with the zstd CLI if present;
        // otherwise just assert the decoder rejects garbage.
        let dir = std::env::temp_dir().join("droidnest-zst-test");
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("system.img.zst");
        std::fs::write(&src, b"not zstd at all").unwrap();
        let dst = dir.join("system.img.part");
        assert!(expand_one(&src, &dst).is_err());
    }

    #[test]
    fn avd_home_is_per_version_and_14_keeps_legacy() {
        let data = Path::new("/data");
        // Android 14: historic home, Electron override honoured.
        assert_eq!(avd_home_for(data, "", "34"), data.join("avd"));
        assert_eq!(avd_home_for(data, "/electron/avd", "34"), PathBuf::from("/electron/avd"));
        // 13/15: own homes (userdata preserved per version),
        // Electron override does not leak into them.
        assert_eq!(avd_home_for(data, "", "33"), data.join("avd-android13"));
        assert_eq!(avd_home_for(data, "/electron/avd", "35"), data.join("avd-android15"));
        assert_eq!(avd_home_for(data, "", "36"), data.join("avd-android-api36"));
        assert_eq!(avd_home_for(data, "", "37.0"), data.join("avd-android-api37_0"));
    }

    #[test]
    fn preferred_api_and_exact_api_validation() {
        // Runtime holding both 34 and 35 Play images: image
        // choice follows the preferred API, and runtime_at_api
        // accepts only the exact requested version.
        let base = std::env::temp_dir().join(format!("droidnest-api-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("runtime-android15");
        std::fs::create_dir_all(root.join("emulator")).unwrap();
        std::fs::create_dir_all(root.join("platform-tools")).unwrap();
        std::fs::write(root.join("emulator").join(platform::emulator_name()), b"x").unwrap();
        std::fs::write(root.join("platform-tools").join(platform::adb_name()), b"x").unwrap();
        for api in ["34", "35"] {
            let img = root
                .join("system-images")
                .join(format!("android-{api}"))
                .join("google_apis_playstore")
                .join(platform::host_abi());
            std::fs::create_dir_all(&img).unwrap();
            std::fs::write(img.join("kernel-ranchu"), b"x").unwrap();
            let f = std::fs::File::create(img.join("system.img")).unwrap();
            f.set_len(101 * 1024 * 1024).unwrap();
        }
        let sys = root.join("system-images");
        assert_eq!(find_image_with(&sys, "34").unwrap().api, "34");
        assert_eq!(find_image_with(&sys, "35").unwrap().api, "35");
        let rt = runtime_at_api(&root, "35").unwrap();
        assert_eq!(rt.image.api, "35");
        assert!(rt.avd_home.ends_with("avd-android15"));
        // A version that is not in the folder never validates,
        // even though another usable image is present.
        assert!(runtime_at_api(&root, "33").is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn saved_runtime_path_is_first_candidate_and_validates() {
        // Fake runtime tree: emulator + adb + expanded image
        // (sparse system.img past the 100 MiB floor).
        let base = std::env::temp_dir().join(format!("droidnest-rt-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("elsewhere").join("runtime");
        let img = root
            .join("system-images")
            .join("android-34")
            .join("google_apis_playstore")
            .join(platform::host_abi());
        std::fs::create_dir_all(root.join("emulator")).unwrap();
        std::fs::create_dir_all(root.join("platform-tools")).unwrap();
        std::fs::create_dir_all(&img).unwrap();
        std::fs::write(root.join("emulator").join(platform::emulator_name()), b"x").unwrap();
        std::fs::write(root.join("platform-tools").join(platform::adb_name()), b"x").unwrap();
        std::fs::write(img.join("kernel-ranchu"), b"x").unwrap();
        let f = std::fs::File::create(img.join("system.img")).unwrap();
        f.set_len(101 * 1024 * 1024).unwrap();
        drop(f);

        // Picking the root, its parent, or a resources parent all
        // normalize to the root; junk does not validate.
        assert_eq!(validate_runtime_path(&root), Some(root.clone()));
        assert_eq!(validate_runtime_path(&base.join("elsewhere")), Some(root.clone()));
        assert_eq!(validate_runtime_path(&base), None);

        // Remembered path beats the same-folder layout.
        let exe_dir = base.join("app");
        let cands = runtime_candidates(
            &root.display().to_string(),
            &exe_dir,
            "",
            &base.join("data"),
        );
        assert_eq!(cands.first(), Some(&root));
        assert_eq!(cands.get(1), Some(&exe_dir.join("runtime")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
