//! Android version download / replace / switch.
//!
//! Catalog: Android 14 (API 34) is the bundled runtime
//! (`runtime/`); Android 11 (30), 12 (31), 12L (32), 13 (33),
//! 15 (35), 16 (36), 16.1 (36.1) and 17 (37.0, stable since
//! 2026-06 — the newest) install side by side as
//! `runtime-android<slug>/` next to it. All verified listed
//! as x86_64 + arm64 google_apis_playstore images in Google's
//! sys-img XML on 2026-12-20 (37.2 is dev-channel only and
//! deliberately excluded). Switching only changes which folder is active
//! (persisted in Settings) — nothing is deleted, and each
//! version keeps its own AVD/userdata (see
//! runtime::avd_home_for), so switching back restores that
//! version's apps and data exactly. Apps are not carried
//! across versions: Android userdata cannot safely downgrade.
//!
//! Where a version package comes from, in order:
//! 1. GitHub Release asset `runtime-android<slug>.zip` (per-OS suffix on Linux/macOS,
//!    split `.part-NN` supported) from sayyidlan/DroidNest,
//!    size + SHA-256 verified fail-closed exactly like the
//!    bundled runtime (download::fetch_version_parts). As of
//!    2026-12-18 no such asset is published yet — this path is
//!    framework-ready for when Sayyid uploads them.
//! 2. If (and only if) the release has no such asset, Google's
//!    official google_apis_playstore system image for that API
//!    level from dl.google.com — verified listed for both
//!    every catalog API, x86_64 and arm64-v8a —
//!    assembled with the bundled emulator/platform-tools
//!    (hardlinked, so ~no extra disk) into the same layout.
//!    Exact size from Google's XML is verified; Google only
//!    publishes SHA-1 there, which is not verified (same trust
//!    level as the existing Linux/macOS Google deploy).
//! Malformed GitHub metadata (missing digest, wrong host, …)
//! never falls through to path 2: it fails closed.
//!
//! Install is transactional: download + verify + unpack into a
//! staging folder, validate the exact API/Play/ABI, move into
//! place, then persist the switch and verify discovery finds
//! it. Any failure before the persist leaves Settings
//! untouched; a failure after it rolls Settings back to the
//! previous version/path. The previous runtime folder and all
//! userdata are never modified.
//!
//! Caller contract (main.rs): Android must be STOPPED before
//! download_and_switch runs. Settings UI hook (section 0,
//! after the runtime-location row):
//! ```ignore
//! // App fields: av_state: android_version::VersionUiState,
//! //             av_pending: Option<u32>,
//! //             avt: i18n::AndroidVersionStrings (refresh with lt/it)
//! // Msg: AndroidVersionSwitched(Result<Runtime, String>, u32)
//! let pal_box = android_version::BoxPalette {
//!     surface: pal.surface1, border: pal.border, text: pal.text,
//!     secondary: pal.secondary, muted: pal.muted,
//!     accent_fill: pal.accent_fill, accent_hover: pal.accent_hover,
//!     control: pal.control, control_hover: pal.control_hover, red: pal.red,
//! };
//! let cur_ver = self.runtime.as_ref()
//!     .and_then(|rt| android_version::version_for_api(&rt.image.api))
//!     .unwrap_or(self.settings.android_version);
//! let cur_root = self.runtime.as_ref().map(|rt| rt.root.clone());
//! if let Some(android_version::VersionAction::Switch(v)) =
//!     android_version::settings_ui(ui, &pal_box, rtl, &self.avt,
//!         cur_ver, cur_root.as_deref(), &mut self.av_state)
//! {
//!     if matches!(self.status, Status::Starting | Status::Ready) {
//!         self.av_pending = Some(v);   // run after Msg::Stopped
//!         self.stop_runtime();
//!     } else if self.status == Status::Stopped {
//!         self.start_android_version_switch(v); // thread below
//!     }
//! }
//! // In Msg::Stopped handler: if let Some(v) = self.av_pending.take()
//! //     { self.start_android_version_switch(v); }
//! // start_android_version_switch: like start_runtime_download —
//! // av_state.busy = true, status = Deploying, spawn thread with
//! // a Settings clone calling download_and_switch(v, runtime.as_ref(),
//! // &mut settings, &progress, &log), send
//! // Msg::AndroidVersionSwitched(result, v); progress reuses
//! // Msg::RuntimeProgress into av_state.progress.
//! // On Ok(rt): settings = Settings::load() (switch persisted),
//! // runtime = Some(rt), runtime_path_input sync, status = Stopped,
//! // av_state.busy = false. On Err(e): av_state.error = Some(e),
//! // busy = false, redetect() (settings were rolled back on disk).
//! ```

use crate::download::{self, Progress, RuntimePart};
use crate::i18n::{android_version_log, log_fill, log_strings, AndroidVersionStrings};
use crate::platform;
use crate::runtime::{self, Runtime};
use crate::settings::Settings;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VersionInfo {
    /// Settings key. 12L encodes as 125, 16.1 as 161.
    pub version: u32,
    /// Display label ("12L", "16.1", "17", …).
    pub label: &'static str,
    /// Folder/asset slug ("12l", "16-1", "17", …).
    pub slug: &'static str,
    /// Google package / image-folder API ("30" … "36.1", "37.0").
    pub api_dir: &'static str,
    /// Ships with DroidNest (the `runtime/` folder).
    pub bundled: bool,
    /// Newest stable Android (badge in settings).
    pub latest: bool,
}

const fn v(version: u32, label: &'static str, slug: &'static str, api_dir: &'static str) -> VersionInfo {
    VersionInfo { version, label, slug, api_dir, bundled: false, latest: false }
}

pub const CATALOG: [VersionInfo; 9] = [
    v(11, "11", "11", "30"),
    v(12, "12", "12", "31"),
    v(125, "12L", "12l", "32"),
    v(13, "13", "13", "33"),
    VersionInfo { version: 14, label: "14", slug: "14", api_dir: "34", bundled: true, latest: false },
    v(15, "15", "15", "35"),
    v(16, "16", "16", "36"),
    v(161, "16.1", "16-1", "36.1"),
    VersionInfo { version: 17, label: "17", slug: "17", api_dir: "37.0", bundled: false, latest: true },
];

pub fn info(version: u32) -> Option<VersionInfo> {
    CATALOG.iter().copied().find(|v| v.version == version)
}

/// Image-folder API for a catalog version; unknown versions
/// fall back to bundled Android 14 (settings sanitization
/// makes this unreachable in practice).
pub fn api_dir_for_version(version: u32) -> &'static str {
    info(version).map(|v| v.api_dir).unwrap_or("34")
}

pub fn label_for_version(version: u32) -> String {
    info(version).map(|v| v.label.to_string()).unwrap_or_else(|| version.to_string())
}

pub fn version_for_api(api: &str) -> Option<u32> {
    CATALOG
        .iter()
        .find(|v| v.api_dir == api)
        .map(|v| v.version)
}

/// Folder name a version installs into, next to the bundled
/// runtime. Android 14 keeps the historic `runtime`.
pub fn dir_name(version: u32) -> String {
    match info(version) {
        Some(v) if v.bundled => "runtime".to_string(),
        Some(v) => format!("runtime-android{}", v.slug),
        None => format!("runtime-android{version}"),
    }
}

/// GitHub Release asset base name for a version package.
/// (Catalog API; download.rs resolves the actual parts.)
#[allow(dead_code)]
pub fn asset_base(version: u32) -> String {
    download::version_asset_base(info(version).map(|v| v.slug).unwrap_or("14"))
}

/// Folder version folders live in: the current runtime's
/// parent (so they sit beside `runtime/`), or the usual
/// download base when no runtime exists yet.
pub fn parent_dir(current: Option<&Runtime>) -> PathBuf {
    match current.and_then(|rt| rt.root.parent().map(|p| p.to_path_buf())) {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => runtime::runtime_base_dir(),
    }
}

pub fn version_dir(parent: &Path, version: u32) -> PathBuf {
    parent.join(dir_name(version))
}

/// Catalog versions with a valid runtime folder under
/// `parent` (exact API + Play image + host ABI). The current
/// version counts as installed even if its folder has an
/// unusual name/location.
pub fn installed_in(parent: &Path, current_version: Option<u32>) -> Vec<u32> {
    CATALOG
        .iter()
        .filter(|v| {
            Some(v.version) == current_version
                || runtime::runtime_at_api(&version_dir(parent, v.version), v.api_dir).is_some()
        })
        .map(|v| v.version)
        .collect()
}

#[allow(dead_code)] // catalog API; settings_ui uses installed_in
pub fn installed_versions(current: Option<&Runtime>) -> Vec<u32> {
    let cur = current.and_then(|rt| version_for_api(&rt.image.api));
    installed_in(&parent_dir(current), cur)
}

// ---------- Switch transaction ----------

/// Settings fields a switch touches, captured for rollback.
#[derive(Clone, Debug)]
pub struct SwitchSnapshot {
    pub version: u32,
    pub runtime_path: String,
    pub prev_version: u32,
    pub prev_path: String,
    pub lawnchair_done: bool,
}

fn snapshot(settings: &Settings) -> SwitchSnapshot {
    SwitchSnapshot {
        version: settings.android_version,
        runtime_path: settings.runtime_path.clone(),
        prev_version: settings.android_version_prev,
        prev_path: settings.runtime_path_prev.clone(),
        lawnchair_done: settings.lawnchair_done,
    }
}

/// First-boot setup (Lawnchair) is per-AVD, but its
/// done-flags are global. A version whose userdata does not
/// exist yet must run setup on its first boot, so switching
/// to it clears the flags. Setup is idempotent, so switching
/// back to an already-set-up version re-running it is harmless.
pub fn reset_first_boot_flags(settings: &mut Settings) {
    settings.lawnchair_done = false;
}

fn userdata_present(rt: &Runtime) -> bool {
    rt.avd_dir()
        .join("userdata-qemu.img")
        .metadata()
        .map(|m| m.len() > 0)
        .unwrap_or(false)
}

/// Point Settings at `root` as Android `version`, recording
/// the previous version/path for rollback. Validates the
/// folder is exactly that version first; on validation
/// failure Settings is untouched. Does not persist — see
/// switch_with.
pub fn apply_switch(
    settings: &mut Settings,
    version: u32,
    root: &Path,
) -> Result<Runtime, String> {
    let v = info(version).ok_or_else(|| log_strings().runtime_unusable)?;
    let rt = runtime::runtime_at_api(root, v.api_dir)
        .ok_or_else(|| log_strings().runtime_unusable)?;
    settings.android_version_prev = settings.android_version;
    settings.runtime_path_prev = settings.runtime_path.clone();
    settings.android_version = version;
    settings.runtime_path = root.display().to_string();
    if !userdata_present(&rt) {
        reset_first_boot_flags(settings);
    }
    runtime::set_preferred_api(v.api_dir);
    Ok(rt)
}

/// Undo apply_switch exactly (version, path, prev-record and
/// first-boot flags), restoring the previous preferred API.
pub fn rollback_switch(settings: &mut Settings, snap: &SwitchSnapshot) {
    settings.android_version = snap.version;
    settings.runtime_path = snap.runtime_path.clone();
    settings.android_version_prev = snap.prev_version;
    settings.runtime_path_prev = snap.prev_path.clone();
    settings.lawnchair_done = snap.lawnchair_done;
    runtime::set_preferred_api(api_dir_for_version(snap.version));
}

/// Apply + persist + verify, rolling back (and persisting the
/// rollback) when verification fails. `persist` is Settings::
/// save in production; injected so tests never touch the real
/// settings file. Verification runs after persisting because
/// production verification is runtime::discover(), which reads
/// Settings from disk.
pub fn switch_with(
    settings: &mut Settings,
    version: u32,
    root: &Path,
    verify: impl FnOnce(&Runtime) -> Result<(), String>,
    persist: impl Fn(&Settings),
) -> Result<Runtime, String> {
    let snap = snapshot(settings);
    let rt = apply_switch(settings, version, root)?;
    persist(settings);
    match verify(&rt) {
        Ok(()) => Ok(rt),
        Err(e) => {
            rollback_switch(settings, &snap);
            persist(settings);
            Err(e)
        }
    }
}

/// Production verification: discovery (reading the just-saved
/// Settings) must find exactly this folder and API level.
fn verify_discoverable(version: u32, root: &Path) -> Result<Runtime, String> {
    let api = api_dir_for_version(version);
    match runtime::discover() {
        Some(rt) if rt.root == root && rt.image.api == api => Ok(rt),
        _ => Err(log_strings().runtime_unusable),
    }
}

fn switch_persisted(
    settings: &mut Settings,
    version: u32,
    root: &Path,
    log: &dyn Fn(String),
) -> Result<Runtime, String> {
    let t = android_version_log();
    let result = switch_with(
        settings,
        version,
        root,
        |_| verify_discoverable(version, root).map(|_| ()),
        |s| s.save(),
    );
    match result {
        Ok(_) => {
            // Return the discovered Runtime (avd_home etc. from
            // the real discovery path), falling back to the
            // validated one.
            let rt = match verify_discoverable(version, root) {
                Ok(rt) => rt,
                Err(_) => runtime::runtime_at_api(root, api_dir_for_version(version))
                    .ok_or_else(|| log_strings().runtime_unusable)?,
            };
            log(log_fill(&t.log_switched, "version", &label_for_version(version)));
            Ok(rt)
        }
        Err(e) => {
            log(log_fill(
                &t.log_rollback,
                "version",
                &label_for_version(settings.android_version),
            ));
            Err(e)
        }
    }
}

// ---------- Download + install ----------

/// Download verified parts into `dl_dir` and join split parts
/// into one zip. Already-present parts are re-verified by
/// digest before being trusted (resume after a crash), and
/// every download is size + SHA-256 checked by
/// download_resumable — a corrupt part is never joined.
fn download_parts(
    parts: &[RuntimePart],
    dl_dir: &Path,
    progress: &dyn Fn(Progress),
    log: &dyn Fn(String),
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dl_dir).map_err(|e| e.to_string())?;
    let total_size: u64 = parts.iter().map(|p| p.size).sum();
    let mut part_paths: Vec<PathBuf> = Vec::new();
    let mut base_done: u64 = 0;
    for part in parts {
        let dest = dl_dir.join(&part.name);
        let already = dest
            .metadata()
            .map(|m| m.len() == part.size && part.size > 0)
            .unwrap_or(false)
            && match &part.sha256 {
                Some(want) => download::sha256_file(&dest)
                    .map(|got| got.eq_ignore_ascii_case(want))
                    .unwrap_or(false),
                None => false, // version parts always carry a digest
            };
        if already {
            log(log_fill(&log_strings().part_skip, "name", &part.name));
        } else {
            let base = base_done;
            download::download_resumable(
                &part.url,
                &dest,
                Some(part.size),
                part.sha256.as_deref(),
                &|p| {
                    progress(Progress {
                        done: base + p.done,
                        total: Some(total_size),
                        speed: p.speed,
                    })
                },
            )?;
        }
        base_done += part.size;
        part_paths.push(dest);
    }
    if part_paths.len() == 1 {
        return Ok(part_paths.into_iter().next().unwrap());
    }
    // Join split parts, capping each at its verified size so a
    // part that grew on disk cannot inflate the result.
    log(log_strings().merging);
    let joined_path = dl_dir.join("joined-runtime.zip");
    let tmp = dl_dir.join("joined-runtime.zip.joining");
    {
        let mut out = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut joined: u64 = 0;
        for (path, part) in part_paths.iter().zip(parts.iter()) {
            let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
            use std::io::Read;
            let n = std::io::copy(&mut std::io::Read::by_ref(&mut f).take(part.size), &mut out)
                .map_err(|e| e.to_string())?;
            if n != part.size {
                let _ = std::fs::remove_file(&tmp);
                return Err(log_strings().err_size_mismatch);
            }
            joined += n;
        }
        use std::io::Write;
        out.flush().ok();
        if joined != total_size {
            let _ = std::fs::remove_file(&tmp);
            return Err(log_strings().err_size_mismatch);
        }
    }
    let _ = std::fs::remove_file(&joined_path);
    std::fs::rename(&tmp, &joined_path).map_err(|e| e.to_string())?;
    Ok(joined_path)
}

/// Build the version runtime inside `staging` (GitHub package
/// if published, else Google system image + bundled emulator).
/// Settings and the current runtime are never touched here.
fn install_to_staging(
    version: u32,
    api: &str,
    current: Option<&Runtime>,
    staging: &Path,
    dl_dir: &Path,
    progress: &dyn Fn(Progress),
    log: &dyn Fn(String),
) -> Result<(), String> {
    let t = android_version_log();
    match download::fetch_version_parts(info(version).map(|v| v.slug).unwrap_or("14")) {
        Ok(parts) => {
            let zip = download_parts(&parts, dl_dir, progress, log)?;
            runtime::verify_archive(&zip)?;
            runtime::unpack_runtime_zip(&zip, staging, log)?;
        }
        Err(e) if download::is_no_asset_error(&e) => {
            // No version package published yet: assemble from
            // Google's official system image + the bundled
            // emulator/platform-tools/IME (hardlinked clone).
            let Some(cur) = current else {
                return Err(t.need_bundled_first.clone());
            };
            log(log_fill(&t.log_google_fallback, "version", &label_for_version(version)));
            crate::applog::append(&format!(
                "android version {version} source: Google dl.google.com official system image (Android SDK license terms apply)"
            ));
            let comp = download::fetch_google_system_image(api)?;
            std::fs::create_dir_all(dl_dir).map_err(|e| e.to_string())?;
            let zip = dl_dir.join(&comp.name);
            let already = zip.metadata().map(|m| m.len() == comp.size).unwrap_or(false);
            if !already {
                download::download_resumable(&comp.url, &zip, Some(comp.size), None, progress)?;
            }
            for dir in ["emulator", "platform-tools", "ime"] {
                let src = cur.root.join(dir);
                if src.is_dir() {
                    runtime::link_or_copy_tree(&src, &staging.join(dir))
                        .map_err(|e| e.to_string())?;
                }
            }
            let image_dest = staging
                .join("system-images")
                .join(format!("android-{api}"))
                .join("google_apis_playstore")
                .join(platform::host_abi());
            runtime::unpack_component_zip(&zip, &image_dest, &["system.img"], log)?;
            for p in [
                staging.join("emulator").join(platform::emulator_name()),
                staging.join("emulator").join(platform::qemu_img_name()),
                staging.join("platform-tools").join(platform::adb_name()),
            ] {
                platform::make_executable(&p);
            }
        }
        // Malformed metadata / missing digest / wrong host:
        // fail closed, never silently reroute to another source.
        Err(e) => return Err(e),
    }
    runtime::expand_compressed_images(staging, log)
}

/// Move a validated staging folder into its final place. An
/// existing invalid folder is renamed aside (never deleted —
/// it might contain something the user put there); if the
/// move fails, the aside rename is undone.
fn move_into_place(staging: &Path, target: &Path) -> Result<(), String> {
    if !target.exists() {
        return std::fs::rename(staging, target).map_err(|e| e.to_string());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "runtime".to_string());
    let aside = target.with_file_name(format!(".{name}.broken-{stamp}"));
    std::fs::rename(target, &aside).map_err(|e| e.to_string())?;
    match std::fs::rename(staging, target) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::rename(&aside, target);
            Err(e.to_string())
        }
    }
}

/// Download (if needed) Android `version`, install it beside
/// the current runtime, and switch to it transactionally.
/// Android must already be stopped (caller contract).
/// On any error the previous version/path remain active and
/// all userdata is untouched; downloaded parts are kept for
/// resume. Switching to an already-installed version is a
/// pure Settings transaction, no download.
pub fn download_and_switch(
    version: u32,
    current: Option<&Runtime>,
    settings: &mut Settings,
    progress: &dyn Fn(Progress),
    log: &dyn Fn(String),
) -> Result<Runtime, String> {
    let t = android_version_log();
    let v = info(version).ok_or_else(|| log_strings().runtime_unusable)?;
    if let Some(cur) = current {
        if version_for_api(&cur.image.api) == Some(version) {
            log(log_fill(&t.log_already_current, "version", &label_for_version(version)));
            return Ok(cur.clone());
        }
    }
    let parent = parent_dir(current);
    let target = version_dir(&parent, version);
    if runtime::runtime_at_api(&target, v.api_dir).is_some() {
        return switch_persisted(settings, version, &target, log);
    }
    if v.bundled {
        // Android 14 missing is the normal first-launch deploy
        // flow (one-click deploy), not a version download.
        return Err(t.need_bundled_first.clone());
    }
    log(log_fill(&t.log_downloading, "version", &label_for_version(version)));
    let staging = parent.join(format!(
        ".runtime-android{}.staging-{}", v.slug,
        std::process::id()
    ));
    let dl_dir = parent.join(format!(".droidnest-download-android{}", v.slug));
    // Only ever clear our own staging folder.
    if staging
        .file_name()
        .map(|n| n.to_string_lossy().contains(".staging-"))
        .unwrap_or(false)
    {
        let _ = std::fs::remove_dir_all(&staging);
    }
    let installed = install_to_staging(version, v.api_dir, current, &staging, &dl_dir, progress, log)
        .and_then(|()| {
            // Exact-version gate before anything becomes active:
            // wrong API / non-Play / wrong ABI never switches.
            runtime::runtime_at_api(&staging, v.api_dir)
                .map(|_| ())
                .ok_or_else(|| log_strings().runtime_unusable)
        });
    if let Err(e) = installed {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    if let Err(e) = move_into_place(&staging, &target) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    let rt = switch_persisted(settings, version, &target, log)?;
    // Success: reclaim the downloaded package files.
    let _ = std::fs::remove_dir_all(&dl_dir);
    Ok(rt)
}

// ---------- Settings UI (unified box style) ----------

/// Palette subset the version box needs, filled from main.rs's
/// Palette so the box matches every other settings box
/// (BOX_RADIUS 20 squircle, 1px hairline, surface1 fill inside
/// the surface2 modal, CONTROL_RADIUS 14 buttons).
#[derive(Clone, Copy)]
pub struct BoxPalette {
    pub surface: egui::Color32,
    pub border: egui::Color32,
    pub text: egui::Color32,
    pub secondary: egui::Color32,
    pub muted: egui::Color32,
    pub accent_fill: egui::Color32,
    pub accent_hover: egui::Color32,
    pub control: egui::Color32,
    pub control_hover: egui::Color32,
    pub red: egui::Color32,
    pub border_strong: egui::Color32,
}

#[derive(Default)]
pub struct VersionUiState {
    pub busy: bool,
    pub busy_version: u32,
    pub progress: Option<Progress>,
    pub error: Option<String>,
    pub confirm: Option<u32>,
    installed: Vec<u32>,
    installed_at: Option<std::time::Instant>,
}

impl VersionUiState {
    /// Force the installed-version check on next frame (call
    /// after a switch finishes, success or failure).
    pub fn invalidate_installed(&mut self) {
        self.installed_at = None;
    }
}

pub enum VersionAction {
    /// User confirmed: stop Android if running, then run
    /// download_and_switch on a background thread.
    Switch(u32),
}

/// Same one button style as main.rs cds_button (button_style
/// metrics: height 38, radius 14, font 13.5, pad-x 18,
/// min-width 80; primary = accent fill/no stroke, secondary =
/// control fill + hairline; hover fill, press squish 0.975).
/// Custom-painted because egui::Button defaults (36 high,
/// 13pt, 16 pad, stroke on primary) made 下载并切换 look
/// like a different pill next to 一键部署.
fn box_button(
    ui: &mut egui::Ui,
    pal: &BoxPalette,
    label: &str,
    primary: bool,
    enabled: bool,
) -> egui::Response {
    use crate::button_style as bs;
    let (fill, fill_hover, color, stroke) = if primary {
        (pal.accent_fill, pal.accent_hover, egui::Color32::WHITE, egui::Color32::TRANSPARENT)
    } else {
        (pal.control, pal.control_hover, pal.text, pal.border)
    };
    let font = egui::FontId::proportional(bs::FONT_SIZE);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), color);
    let width = (galley.size().x + bs::PAD_X * 2.0)
        .max(bs::MIN_WIDTH.min(ui.available_width()))
        .min(ui.available_width());
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, bs::HEIGHT), sense);
    let hover_t = ui.ctx().animate_value_with_time(
        response.id.with("hover"),
        if enabled && response.hovered() { 1.0 } else { 0.0 },
        0.15,
    );
    let press = ui.ctx().animate_value_with_time(
        response.id.with("press"),
        if enabled && response.is_pointer_button_down_on() { 0.975 } else { 1.0 },
        0.06,
    );
    let face = egui::Rect::from_center_size(rect.center(), rect.size() * press);
    let fade = |c: egui::Color32| {
        if enabled { c } else { c.gamma_multiply(0.45) }
    };
    let face_fill = fade(egui::Color32::from_rgb(
        (fill.r() as f32 + (fill_hover.r() as f32 - fill.r() as f32) * hover_t) as u8,
        (fill.g() as f32 + (fill_hover.g() as f32 - fill.g() as f32) * hover_t) as u8,
        (fill.b() as f32 + (fill_hover.b() as f32 - fill.b() as f32) * hover_t) as u8,
    ));
    ui.painter().rect(
        face,
        egui::CornerRadius::same(bs::RADIUS as u8),
        face_fill,
        egui::Stroke::new(1.0_f32, fade(stroke)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(face.center(), egui::Align2::CENTER_CENTER, label, font, fade(color));
    response
}

/// The Android-version settings box: one unified box with a
/// row per catalog version (current / bundled / downloaded
/// badges, Download & switch or Switch button), inline
/// confirmation, progress and error lines.
pub fn settings_ui(
    ui: &mut egui::Ui,
    pal: &BoxPalette,
    rtl: bool,
    t: &AndroidVersionStrings,
    current_version: u32,
    current_root: Option<&Path>,
    state: &mut VersionUiState,
) -> Option<VersionAction> {
    // Installed check stats the version folders; refresh at
    // most every 2 s (and immediately after a switch finishes).
    let stale = state
        .installed_at
        .map(|at| at.elapsed() >= std::time::Duration::from_secs(2))
        .unwrap_or(true);
    if stale && !state.busy {
        let parent = match current_root.and_then(|r| r.parent()) {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => runtime::runtime_base_dir(),
        };
        state.installed = installed_in(&parent, Some(current_version));
        state.installed_at = Some(std::time::Instant::now());
    }
    let mut action = None;
    egui::Frame::new()
        .fill(pal.surface)
        .stroke(egui::Stroke::new(1.0_f32, pal.border))
        .corner_radius(20)
        .inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 14 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(&t.title).size(14.0).color(pal.text));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(&t.desc).size(12.0).color(pal.muted));
            ui.add_space(10.0);
            for v in CATALOG {
                ui.separator();
                ui.add_space(8.0);
                let is_current = v.version == current_version;
                let is_installed = state.installed.contains(&v.version);
                let badges = [
                    v.latest.then_some("Latest"),
                    is_current.then_some(t.current.as_str()),
                    v.bundled.then_some(t.bundled.as_str()),
                    (!v.bundled && is_installed && !is_current)
                        .then_some(t.installed.as_str()),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
                let direction = if rtl {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::left_to_right(egui::Align::Center)
                };
                ui.with_layout(direction, |ui| {
                    ui.label(
                        egui::RichText::new(format!("Android {}", v.label))
                            .size(14.0)
                            .color(pal.text),
                    );
                    if !badges.is_empty() {
                        ui.label(egui::RichText::new(badges).size(12.0).color(pal.secondary));
                    }
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if is_current {
                                box_button(ui, pal, &t.current, false, false);
                            } else {
                                let label = if is_installed {
                                    &t.switch_to
                                } else {
                                    &t.download_switch
                                };
                                if box_button(ui, pal, label, !is_installed, !state.busy)
                                    .clicked()
                                {
                                    state.confirm = Some(v.version);
                                    state.error = None;
                                }
                            }
                        },
                    );
                });
                ui.add_space(8.0);
            }
            if let Some(version) = state.confirm {
                ui.separator();
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(log_fill(
                        &t.confirm_body,
                        "version",
                        &label_for_version(version),
                    ))
                    .size(13.0)
                    .color(pal.secondary),
                );
                ui.add_space(10.0);
                let direction = if rtl {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::left_to_right(egui::Align::Center)
                };
                ui.with_layout(direction, |ui| {
                    if box_button(ui, pal, &t.confirm_btn, true, !state.busy).clicked() {
                        state.confirm = None;
                        action = Some(VersionAction::Switch(version));
                    }
                    if box_button(ui, pal, &t.cancel, false, !state.busy).clicked() {
                        state.confirm = None;
                    }
                });
            }
            if state.busy {
                ui.add_space(10.0);
                let p = state.progress.unwrap_or_default();
                ui.label(
                    egui::RichText::new(
                        log_fill(&t.busy, "version", &state.busy_version.to_string())
                            .replace("{pct}", &p.pct().to_string()),
                    )
                    .size(13.0)
                    .color(pal.secondary),
                );
                ui.add_space(6.0);
                crate::button_style::progress_bar(ui, p.pct() as f32 / 100.0, pal.accent_fill, pal.control_hover, pal.border_strong, pal.text);
            }
            if let Some(err) = &state.error {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(log_fill(&t.failed, "error", err))
                        .size(13.0)
                        .color(pal.red),
                );
            }
        });
    ui.add_space(12.0);
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fake valid runtime tree for `api` at `root` (sparse
    /// system.img past find_image's 100 MiB floor).
    fn fake_runtime(root: &Path, api: u32) {
        std::fs::create_dir_all(root.join("emulator")).unwrap();
        std::fs::create_dir_all(root.join("platform-tools")).unwrap();
        std::fs::write(root.join("emulator").join(platform::emulator_name()), b"x").unwrap();
        std::fs::write(root.join("platform-tools").join(platform::adb_name()), b"x").unwrap();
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

    fn temp_base(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "droidnest-av-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn catalog_mapping_and_names() {
        assert_eq!(CATALOG.len(), 9);
        assert_eq!(api_dir_for_version(11), "30");
        assert_eq!(api_dir_for_version(125), "32"); // 12L
        assert_eq!(api_dir_for_version(14), "34");
        assert_eq!(api_dir_for_version(16), "36");
        assert_eq!(api_dir_for_version(161), "36.1");
        assert_eq!(api_dir_for_version(17), "37.0"); // newest stable
        assert_eq!(api_dir_for_version(99), "34"); // bundled fallback
        assert_eq!(version_for_api("33"), Some(13));
        assert_eq!(version_for_api("37.0"), Some(17));
        assert_eq!(version_for_api("37"), None);
        assert!(info(14).unwrap().bundled);
        assert!(info(17).unwrap().latest && !info(17).unwrap().bundled);
        assert_eq!(label_for_version(125), "12L");
        assert_eq!(dir_name(14), "runtime");
        assert_eq!(dir_name(125), "runtime-android12l");
        assert_eq!(dir_name(17), "runtime-android17");
        assert!(asset_base(13).starts_with("runtime-android13"));
        assert!(asset_base(15).starts_with("runtime-android15"));
    }

    #[test]
    fn switch_success_records_prev_and_persists_once() {
        let base = temp_base("switch-ok");
        let root15 = base.join("runtime-android15");
        fake_runtime(&root15, 35);
        let mut s = Settings::default();
        s.runtime_path = base.join("runtime").display().to_string();
        let persists = std::cell::Cell::new(0);
        let rt = switch_with(
            &mut s,
            15,
            &root15,
            |rt| {
                assert_eq!(rt.image.api, "35");
                Ok(())
            },
            |_| persists.set(persists.get() + 1),
        )
        .unwrap();
        assert_eq!(rt.image.api, "35");
        assert_eq!(s.android_version, 15);
        assert_eq!(s.runtime_path, root15.display().to_string());
        assert_eq!(s.android_version_prev, 14);
        assert_eq!(s.runtime_path_prev, base.join("runtime").display().to_string());
        assert_eq!(persists.get(), 1);
        runtime::set_preferred_api("34");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn switch_verify_failure_rolls_back_exactly() {
        let base = temp_base("switch-rollback");
        let root13 = base.join("runtime-android13");
        fake_runtime(&root13, 33);
        let mut s = Settings::default();
        s.runtime_path = base.join("runtime").display().to_string();
        s.android_version_prev = 15;
        s.runtime_path_prev = base.join("runtime-android15").display().to_string();
        s.lawnchair_done = true;
        let persists = std::cell::Cell::new(0);
        let err = switch_with(
            &mut s,
            13,
            &root13,
            |_| Err("discovery failed".to_string()),
            |_| persists.set(persists.get() + 1),
        )
        .unwrap_err();
        assert_eq!(err, "discovery failed");
        // Everything back to the pre-switch state, including
        // the older prev-record and first-boot flags.
        assert_eq!(s.android_version, 14);
        assert_eq!(s.runtime_path, base.join("runtime").display().to_string());
        assert_eq!(s.android_version_prev, 15);
        assert_eq!(
            s.runtime_path_prev,
            base.join("runtime-android15").display().to_string()
        );
        assert!(s.lawnchair_done);
        assert_eq!(persists.get(), 2); // switch + rollback both persisted
        assert_eq!(runtime::preferred_api(), "34");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn switch_to_wrong_version_folder_is_rejected_untouched() {
        let base = temp_base("switch-wrong");
        let root14 = base.join("runtime");
        fake_runtime(&root14, 34);
        let mut s = Settings::default();
        s.runtime_path = root14.display().to_string();
        // Folder holds Android 14; claiming it is 15 must fail
        // before Settings changes at all.
        assert!(apply_switch(&mut s, 15, &root14).is_err());
        assert_eq!(s.android_version, 14);
        assert_eq!(s.android_version_prev, 0);
        assert!(apply_switch(&mut s, 99, &root14).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn first_boot_flags_reset() {
        let mut s = Settings::default();
        s.lawnchair_done = true;
        reset_first_boot_flags(&mut s);
        assert!(!s.lawnchair_done);
    }

    #[test]
    fn installed_detection_and_move_into_place() {
        let base = temp_base("installed");
        fake_runtime(&base.join("runtime"), 34);
        fake_runtime(&base.join("runtime-android13"), 33);
        // 15 absent; current counts even without a folder check.
        assert_eq!(installed_in(&base, None), vec![13, 14]);
        assert_eq!(installed_in(&base, Some(15)), vec![13, 14, 15]);

        // Move staging over an invalid existing folder: old
        // folder renamed aside, not deleted.
        let staging = base.join(".runtime-android15.staging-1");
        fake_runtime(&staging, 35);
        let target = base.join("runtime-android15");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("keep.txt"), b"user file").unwrap();
        move_into_place(&staging, &target).unwrap();
        assert!(runtime::runtime_at_api(&target, "35").is_some());
        let aside_kept = std::fs::read_dir(&base)
            .unwrap()
            .flatten()
            .any(|e| e.path().join("keep.txt").is_file());
        assert!(aside_kept, "invalid folder must be kept aside");
        assert_eq!(installed_in(&base, None), vec![13, 14, 15]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn download_parts_joins_verified_parts_without_network() {
        // Parts already on disk with matching digests are
        // trusted after re-verification and joined; no network.
        let base = temp_base("parts");
        let dl = base.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let mut parts = Vec::new();
        for (i, data) in [(0u8, b"hello ".as_slice()), (1, b"world".as_slice())] {
            let name = format!("runtime-android13.zip.part-{i:02}");
            std::fs::write(dl.join(&name), data).unwrap();
            parts.push(RuntimePart {
                name,
                url: "https://github.com/x/y".to_string(),
                size: data.len() as u64,
                sha256: Some(download::sha256_file(&dl.join(format!(
                    "runtime-android13.zip.part-{i:02}"
                ))).unwrap()),
            });
        }
        let joined = download_parts(&parts, &dl, &|_| {}, &|_| {}).unwrap();
        assert_eq!(std::fs::read(&joined).unwrap(), b"hello world");
        let _ = std::fs::remove_dir_all(&base);
    }
}
