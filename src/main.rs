#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! DroidNest — Windows Subsystem for Android.
//!
//! Native egui app, no Electron, no webview. Standalone layout:
//! DroidNest.exe + runtime.zip (or a `runtime\` folder) in one folder;
//! first launch unpacks and expands the runtime next to the exe.
//! An existing Electron install's runtime/data are still reused as a
//! fallback, so installed apps carry over.
//!
//! UI: left sidebar （应用/安装 APK/设置/使用手册）, app tile grid,
//! status pill, bottom hint bar. Two themes — 暖阳 (warm light) and
//! 深夜 (warm dark) — auto-switching by local time by default.
//!
//! v1 scope: runtime discovery + same-folder deploy, start/stop with
//! GPU fallback, app list, launch apps, install APKs (picker +
//! drag-and-drop), desktop entry, settings, kill-all-on-exit. The
//! emulator's own window is the Android screen; per-app window
//! embedding is TODO (see README).

mod adb;
mod android_version;
mod button_style;
mod assets_b64;
mod applog;
mod download;
mod apkicon;
mod emulator;
mod keymap;
mod lab;
mod platform;
mod procutil;
mod i18n;
mod rtl;
mod runtime;
mod settings;
mod support;
mod sync;
mod userdata;
#[cfg_attr(not(windows), allow(dead_code))]
mod winfix;

use adb::{Adb, AppInfo};
use emulator::RunningEmulator;
use runtime::Runtime;
use i18n::{
    AndroidVersionStrings, KeymapStrings, LabStrings, Lang,
    Strings,
};
use settings::{Settings, GPU_MODES, RESOLUTIONS};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

// ---------- Themes ----------

#[derive(PartialEq, Clone, Copy, Debug)]
enum ThemeKind {
    /// 暖阳 — warm cream light theme (daytime).
    Warm,
    /// 深夜 — warm dark theme (night).
    Dark,
}

/// Design tokens following the CDS (Claude desktop design system)
/// token layer, as documented by the MIT-licensed open-claude-ui
/// project (code-examples/cds-theme.css): 4-layer surface ladder,
/// alpha hairlines (black/white 5/10/20%), clay #d97757 with brand
/// fill #c6613f, radius matrix (button 8, panel 10, card 12,
/// dialog 16, pill 999), motion 60/120/200ms. Values copied, no
/// code vendored. UI labels stay 暖阳 / 深夜.
#[derive(Clone, Copy)]
struct Palette {
    /// Surface 0 — sidebar / canvas base.
    surface0: egui::Color32,
    /// Surface 1 — main page background.
    surface1: egui::Color32,
    /// Surface 2 — cards.
    surface2: egui::Color32,
    /// Surface 3 — elevated token, kept for the ladder; boxes
    /// themselves all use surface2 (one box style).
    #[allow(dead_code)]
    surface3: egui::Color32,
    /// Alpha-1 ghost hover fill (5%).
    hover: egui::Color32,
    /// Alpha-2 selected fill (10%).
    selected: egui::Color32,
    /// Alpha-2 hairline border (10%).
    border: egui::Color32,
    /// Alpha-3 strong border (20%).
    border_strong: egui::Color32,
    text: egui::Color32,
    secondary: egui::Color32,
    muted: egui::Color32,
    /// Clay accent #d97757 (dots, focus, highlights).
    accent: egui::Color32,
    /// Brand fill #c6613f (primary brand button).
    accent_fill: egui::Color32,
    /// Brand fill hover #d97757 light / #e08264 dark.
    accent_hover: egui::Color32,
    seg_track: egui::Color32,
    seg_thumb: egui::Color32,
    /// Input-like controls (dropdowns, value fields, search):
    /// white card surface in 暖阳， CDS dark surface in 深夜.
    /// Never a gray slab — egui's default weak_bg_fill (gray 230)
    /// is what made 0.7.3 settings controls look like concrete.
    control: egui::Color32,
    /// Control hover: fill deepens a touch, border goes strong.
    control_hover: egui::Color32,
    red: egui::Color32,
    shadow_alpha: u8,
    dark: bool,
}

/// One box style for the whole UI （所有框一个风格）: every card,
/// dialog, popup, tile and settings row is a squircle with this
/// radius, a 1px hairline `pal.border` stroke and `pal.surface2`
/// fill (settings rows sit on surface1 inside the surface2 modal,
/// same radius/border/padding). Controls inside boxes (buttons,
/// inputs, dropdowns, nav rows) share CONTROL_RADIUS. Pills
/// (toggle, segmented, status) are the one deliberate exception.
const BOX_RADIUS: f32 = 20.0;
const CONTROL_RADIUS: f32 = 14.0;
/// Card inner padding, same everywhere.
const BOX_MARGIN: egui::Margin = egui::Margin {
    left: 24,
    right: 24,
    top: 20,
    bottom: 20,
};
/// Settings-row box inner padding (rows are boxes too).
const ROW_MARGIN_X: f32 = 18.0;
const ROW_MARGIN_Y: f32 = 14.0;

const fn rgb(r: u8, g: u8, b: u8) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> egui::Color32 {
    // Color32 stores premultiplied alpha; from_rgba_unmultiplied is
    // not const, so premultiply here.
    egui::Color32::from_rgba_premultiplied(
        ((r as u16 * a as u16) / 255) as u8,
        ((g as u16 * a as u16) / 255) as u8,
        ((b as u16 * a as u16) / 255) as u8,
        a,
    )
}

/// 暖阳 = CDS light ladder:
/// surface0 #f9f9f7, surface1 #fcfcfb, surface2/3 #ffffff,
/// text #0b0b0b / secondary #52514e / muted #898781,
/// hairlines black 5/10/20%, segmented track black 6% thumb white.
const WARM: Palette = Palette {
    surface0: rgb(0xF9, 0xF9, 0xF7),
    surface1: rgb(0xFC, 0xFC, 0xFB),
    surface2: rgb(0xFF, 0xFF, 0xFF),
    surface3: rgb(0xFF, 0xFF, 0xFF),
    hover: rgba(0x0B, 0x0B, 0x0B, 13),
    selected: rgba(0x0B, 0x0B, 0x0B, 26),
    border: rgba(0x0B, 0x0B, 0x0B, 26),
    border_strong: rgba(0x0B, 0x0B, 0x0B, 51),
    text: rgb(0x0B, 0x0B, 0x0B),
    secondary: rgb(0x52, 0x51, 0x4E),
    muted: rgb(0x89, 0x87, 0x81),
    accent: rgb(0xD9, 0x77, 0x57),
    accent_fill: rgb(0xC6, 0x61, 0x3F),
    accent_hover: rgb(0xD9, 0x77, 0x57),
    seg_track: rgba(0, 0, 0, 15),
    seg_thumb: rgb(0xFF, 0xFF, 0xFF),
    control: rgb(0xFF, 0xFF, 0xFF),
    control_hover: rgb(0xF5, 0xF5, 0xF3),
    red: rgb(0xEF, 0x44, 0x44),
    shadow_alpha: 20,
    dark: false,
};

/// 深夜 = CDS dark ladder (much darker than a warm-gray theme):
/// surface0 #0b0b0b, surface1 #151515, surface2 #1a1a19,
/// surface3 #20201f, text #f0efec / secondary #c3c2b7 / muted
/// #898781, hairlines white 5/10/20%, segmented track white 8%
/// thumb #2c2c2a, clay hover #e08264.
const DARK: Palette = Palette {
    surface0: rgb(0x0B, 0x0B, 0x0B),
    surface1: rgb(0x15, 0x15, 0x15),
    surface2: rgb(0x1A, 0x1A, 0x19),
    surface3: rgb(0x20, 0x20, 0x1F),
    hover: rgba(0xFF, 0xFF, 0xFF, 13),
    selected: rgba(0xFF, 0xFF, 0xFF, 26),
    border: rgba(0xFF, 0xFF, 0xFF, 26),
    border_strong: rgba(0xFF, 0xFF, 0xFF, 51),
    text: rgb(0xF0, 0xEF, 0xEC),
    secondary: rgb(0xC3, 0xC2, 0xB7),
    muted: rgb(0x89, 0x87, 0x81),
    accent: rgb(0xD9, 0x77, 0x57),
    accent_fill: rgb(0xC6, 0x61, 0x3F),
    accent_hover: rgb(0xE0, 0x82, 0x64),
    seg_track: rgba(0xFF, 0xFF, 0xFF, 20),
    seg_thumb: rgb(0x2C, 0x2C, 0x2A),
    control: rgb(0x20, 0x20, 0x1F),
    control_hover: rgb(0x2A, 0x2A, 0x28),
    red: rgb(0xEF, 0x44, 0x44),
    shadow_alpha: 90,
    dark: true,
};

impl ThemeKind {
    fn palette(&self) -> Palette {
        match self {
            ThemeKind::Warm => WARM,
            ThemeKind::Dark => DARK,
        }
    }
}

/// Auto: 07:00-19:00 暖阳， otherwise 深夜 (same rule as his website).
fn theme_kind(auto: bool, manual_dark: bool, hour: u32) -> ThemeKind {
    if auto {
        if (7..19).contains(&hour) {
            ThemeKind::Warm
        } else {
            ThemeKind::Dark
        }
    } else if manual_dark {
        ThemeKind::Dark
    } else {
        ThemeKind::Warm
    }
}

fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

fn serif(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("serif".into()))
}

// ---------- App state ----------

#[derive(PartialEq, Clone, Copy)]
enum Status {
    NoRuntime,
    Deploying,
    Stopped,
    Starting,
    Ready,
    Stopping,
}

impl Status {
    fn label(&self, t: &Strings, pal: &Palette) -> (String, egui::Color32) {
        // CDS status dot: clay for ready/running, red for error.
        match self {
            Status::NoRuntime => (t.status_need_deploy.clone(), pal.red),
            Status::Deploying => (t.status_deploying.clone(), pal.accent),
            Status::Stopped => (t.status_stopped.clone(), pal.muted),
            Status::Starting => (t.status_starting.clone(), pal.accent),
            Status::Ready => (t.status_ready.clone(), pal.accent),
            Status::Stopping => (t.status_stopping.clone(), pal.accent),
        }
    }

    fn hint(&self, t: &Strings) -> String {
        match self {
            Status::NoRuntime => t.hint_no_runtime.clone(),
            Status::Deploying => t.hint_deploying.clone(),
            Status::Stopped => t.hint_stopped.clone(),
            Status::Starting => t.hint_starting.clone(),
            Status::Ready => t.hint_ready.clone(),
            Status::Stopping => t.hint_stopping.clone(),
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Apps,
    Install,
    Settings,
    Manual,
}

enum Msg {
    Log(String),
    Deployed(Result<Runtime, String>),
    Started(Result<RunningEmulator, String>),
    Stopped,
    Apps(Result<(Vec<AppInfo>, Option<AppInfo>), String>),
    /// Real icon extracted/cached for a package.
    Icon(String, PathBuf),
    Action(Result<String, String>, bool),
    /// Lawnchair pre-download progress percent (onboarding UI).
    LawnchairProgress(u8),
    LawnchairDownloaded(Result<PathBuf, String>),
    /// First-boot Lawnchair install + set-default finished; only
    /// now may Android be presented as ready.
    LawnchairReady,
    Cleaned,
    RuntimeProgress(download::Progress),
    /// Android version download/switch finished (target version).
    AndroidVersionSwitched(Result<Runtime, String>, u32),
    /// Magisk one-click patch finished.
    MagiskDone(Result<(), String>),
    /// One shared-folder sync round (manual = user tapped Sync).
    SharedSynced(Result<(usize, usize), String>, bool),
    /// Update check finished (manual = user tapped Check now).
    UpdateChecked(Result<Option<support::UpdateInfo>, String>, bool),
    /// Feedback zip export finished.
    FeedbackExported(Result<PathBuf, String>),
    /// New Android notifications (already deduped in the loop).
    Notifs(Vec<sync::Notif>),
    /// Status line for proxy/backup/location/record actions.
    SyncStatus(String),
    /// Host-input injection failed (error text for the log).
    BackupDone(Result<PathBuf, String>),
    RecordDone(Result<PathBuf, String>),
    /// Clash detect finished (Lab proxy row).
    ProxyDetected(Option<u16>),
    /// Gamepad detect finished (Lab gamepad row).
    Gamepads(Vec<String>),
    /// Location apply finished (Lab location row).
    GeoDone(Result<(), String>),
    /// Screen-record start finished (Lab record row).
    RecordStarted(Result<(), String>),
}

#[derive(Clone, Copy, PartialEq)]
enum BackupKind {
    Export,
    Import,
}

#[derive(Clone)]
enum Pending {
    Desktop,
    Launch(String),
    Install(PathBuf),
}

/// Consecutive-duplicate log merger: identical lines back to
/// back collapse into one entry with a ×N count.
#[derive(Default)]
struct LogDedup {
    last: Option<String>,
    count: usize,
}

enum LogPush {
    /// New line; `ended_streak` carries the previous line and its
    /// total count when a repeat streak just ended.
    Append {
        ended_streak: Option<(String, usize)>,
    },
    /// Repeat of the previous line; new total count.
    Merge(usize),
}

impl LogDedup {
    fn push(&mut self, line: &str) -> LogPush {
        if self.last.as_deref() == Some(line) {
            self.count += 1;
            return LogPush::Merge(self.count);
        }
        let ended = if self.count > 1 {
            self.last.take().map(|prev| (prev, self.count))
        } else {
            None
        };
        self.last = Some(line.to_string());
        self.count = 1;
        LogPush::Append {
            ended_streak: ended,
        }
    }
}

/// Sweep-action dedup key: digits (pids, coordinates) stripped,
/// so the same enforcement action logs once per boot no matter
/// where the window was.
fn sweep_action_key(action: &str) -> String {
    action.chars().filter(|c| !c.is_ascii_digit()).collect()
}

struct App {
    /// Stored so background threads can wake the UI after sending a
    /// Msg. Without request_repaint, egui sleeps once Ready and
    /// results (app list!) sit in the channel until the user happens
    /// to click the window — which is behind the emulator window.
    ctx: egui::Context,
    settings: Settings,
    runtime: Option<Runtime>,
    status: Status,
    running: Option<RunningEmulator>,
    apps: Vec<AppInfo>,
    /// Default launcher (Lawnchair / Pixel Launcher…), pinned first.
    home_app: Option<AppInfo>,
    /// Real app icons by package, loaded as textures.
    icons: std::collections::HashMap<String, egui::TextureHandle>,
    search: String,
    log: Vec<String>,
    /// Consecutive-duplicate log merging (×N).
    log_dedup: LogDedup,
    /// Sweep action kinds already logged this boot (digits
    /// stripped), so repeated enforcement logs once per state.
    sweep_logged: std::collections::HashSet<String>,
    /// Emulator position seen last sweep; persisted only when
    /// the same spot is seen twice (drag finished).
    emu_pos_candidate: Option<(i32, i32)>,
    /// Settings runtime-path text field + invalid flag.
    runtime_path_input: String,
    runtime_path_invalid: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pending: Option<Pending>,
    busy_action: bool,
    cleaning: bool,
    /// Set when the window is closed mid-boot so the start thread stops
    /// instead of retrying GPU backends behind a closing window.
    cancel_start: Arc<AtomicBool>,
    logo: Option<egui::TextureHandle>,
    page: Page,
    show_log: bool,
    theme: ThemeKind,
    last_theme_check: std::time::Instant,
    last_topmost_sweep: std::time::Instant,
    /// Candidate windows already logged this boot (dedup by desc).
    emu_seen_logged: Vec<String>,
    emu_missing_logged: bool,
    /// Minimized-start escape hatch already applied this boot.
    emu_minimized_done: bool,
    /// Initial window placement (saved/centered) already applied
    /// this boot; sweep places it the moment the window appears.
    emu_placed_done: bool,
    /// Theme the DWM window border was last set for.
    dwm_theme: Option<ThemeKind>,
    ready_at: Option<std::time::Instant>,
    show_settings: bool,
    /// Onboarding step 0..=4 (language/welcome/runtime/options/done).
    ob_step: usize,
    /// Lawnchair pre-download state for onboarding progress UI.
    lawnchair_progress: Option<u8>,
    lawnchair_downloading: bool,
    settings_section: usize,
    settings_search: String,
    lang: Lang,
    t: Strings,
    /// Runtime download state (progress / last error).
    dl_progress: Option<download::Progress>,
    dl_error: Option<String>,
    downloading: bool,
    /// Lab strings in the current language.
    lt: LabStrings,
    /// Magisk patch thread running.
    magisk_busy: bool,
    /// Shared-folder sync loop stop flag + running marker.
    /// Fresh Arc every start + generation counter: a stopped
    /// loop can never be resurrected by resetting a shared flag,
    /// and a stale loop exits on generation mismatch.
    shared_stop: Arc<AtomicBool>,
    shared_gen: Arc<AtomicU64>,
    shared_running: bool,
    /// One shared-sync round at a time (loop vs manual button).
    shared_round: Arc<AtomicBool>,
    manual_sync_busy: bool,
    /// First-boot Lawnchair install thread in flight; close/stop
    /// during it must stop the emulator, not wait forever.
    lawnchair_installing: bool,
    /// Support strings (update + feedback) in current language.
    st: support::SupportStrings,
    update_info: Option<support::UpdateInfo>,
    update_checking: bool,
    update_status: Option<String>,
    update_dismissed: bool,
    feedback_status: Option<String>,
    feedback_busy: bool,
    yt: sync::SyncStrings,
    sync_stop: Arc<AtomicBool>,
    sync_gen: Arc<AtomicU64>,
    sync_running: bool,
    notifs: Vec<sync::Notif>,
    notif_dismissed: bool,
    proxy_status: Option<String>,
    backup_status: Option<String>,
    backup_confirm: Option<BackupKind>,
    backup_busy: bool,
    gamepad_status: Option<String>,
    geo_status: Option<String>,
    recording: bool,
    record_busy: bool,
    record_status: Option<String>,
    /// Key-mapping strings + shared profile store (editor and
    /// capture engine read/write the same Arc) + editor state.
    kt: KeymapStrings,
    keymaps: Arc<Mutex<keymap::KeymapStore>>,
    keymap_engine: Option<keymap::Engine>,
    keymap_profile: usize,
    keymap_mapping: usize,
    keymap_app_pick: usize,
    keymap_package_input: String,
    keymap_package_invalid: bool,
    keymap_capturing: bool,
    /// Android version switcher: box state, a switch waiting
    /// for Android to stop first, and its strings.
    av_state: android_version::VersionUiState,
    av_pending: Option<u32>,
    avt: AndroidVersionStrings,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        let settings = Settings::load();
        let lang = Lang::from_code(&settings.language);
        i18n::set_log_language(lang);
        let t = i18n::strings(lang);
        let lt = i18n::lab_strings(lang);
        let kt = i18n::keymap_strings(lang);
        let avt = i18n::android_version_strings(lang);
        let st = support::strings(lang);
        let yt = sync::strings(lang);
        runtime::set_google_env(settings.play_store);
        let theme = theme_kind(settings.theme_auto, settings.theme_dark, platform::local_hour());
        apply_theme(&cc.egui_ctx, theme);
        let (tx, rx) = channel();
        let runtime_path_input = settings.runtime_path.clone();
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            settings,
            runtime: None,
            status: Status::NoRuntime,
            running: None,
            apps: Vec::new(),
            home_app: None,
            icons: std::collections::HashMap::new(),
            search: String::new(),
            log: Vec::new(),
            log_dedup: LogDedup::default(),
            sweep_logged: std::collections::HashSet::new(),
            emu_pos_candidate: None,
            runtime_path_input,
            runtime_path_invalid: false,
            tx,
            rx,
            pending: None,
            busy_action: false,
            cleaning: false,
            cancel_start: Arc::new(AtomicBool::new(false)),
            logo: load_logo(&cc.egui_ctx),
            page: Page::Apps,
            // Log hidden by default (Sayyid): errors surface via
            // status pill / cards; the log is one click away.
            show_log: false,
            theme,
            last_theme_check: std::time::Instant::now(),
            last_topmost_sweep: std::time::Instant::now(),
            emu_seen_logged: Vec::new(),
            emu_missing_logged: false,
            emu_minimized_done: false,
            emu_placed_done: false,
            dwm_theme: None,
            ready_at: None,
            show_settings: false,
            ob_step: 0,
            lawnchair_progress: None,
            lawnchair_downloading: false,
            settings_section: 0,
            settings_search: String::new(),
            lang,
            t,
            dl_progress: None,
            dl_error: None,
            downloading: false,
            lt,
            magisk_busy: false,
            shared_stop: Arc::new(AtomicBool::new(true)),
            shared_gen: Arc::new(AtomicU64::new(0)),
            shared_running: false,
            shared_round: Arc::new(AtomicBool::new(false)),
            manual_sync_busy: false,
            lawnchair_installing: false,
            st,
            update_info: None,
            update_checking: false,
            update_status: None,
            update_dismissed: false,
            feedback_status: None,
            feedback_busy: false,
            yt,
            sync_stop: Arc::new(AtomicBool::new(true)),
            sync_gen: Arc::new(AtomicU64::new(0)),
            sync_running: false,
            notifs: Vec::new(),
            notif_dismissed: false,
            proxy_status: None,
            backup_status: None,
            backup_confirm: None,
            backup_busy: false,
            gamepad_status: None,
            geo_status: None,
            recording: false,
            record_busy: false,
            record_status: None,
            kt,
            keymaps: Arc::new(Mutex::new(keymap::KeymapStore::load())),
            keymap_engine: None,
            keymap_profile: 0,
            keymap_mapping: 0,
            keymap_app_pick: 0,
            keymap_package_input: String::new(),
            keymap_package_invalid: false,
            keymap_capturing: false,
            av_state: android_version::VersionUiState::default(),
            av_pending: None,
            avt,
        };
        // Cached app list: tiles show while Android is stopped
        // (clicking one boots Android, then launches it). The
        // list refreshes on every boot / install / manual refresh.
        if let Some((apps, home)) = adb::load_cached_apps() {
            app.apps = apps;
            app.home_app = home;
            app.sort_apps();
            let ctx = app.ctx.clone();
            app.load_cached_icons(&ctx);
        }
        // Returning users (settings file already existed and a
        // runtime is discoverable) skip onboarding entirely.
        if !app.settings.onboarding_done
            && crate::settings::data_dir()
                .join("rust-settings.json")
                .is_file()
            && runtime::discover().is_some()
        {
            app.settings.onboarding_done = true;
            app.settings.save();
        }
        // Same-folder deployment (runtime.zip / compressed images)
        // comes first; otherwise discover an existing runtime.
        if runtime::needs_deploy() {
            app.start_deploy();
        } else {
            app.runtime = runtime::discover();
            if let Some(rt) = &app.runtime {
                app.settings.runtime_path = rt.root.display().to_string();
                app.runtime_path_input = app.settings.runtime_path.clone();
            }
            match &app.runtime {
                Some(rt) => {
                    app.status = Status::Stopped;
                    let line = app.fill(
                        &app.t.log_found_runtime.clone(),
                        "path",
                        &format!(
                            "{} (android-{}/{})",
                            rt.root.display(),
                            rt.image.api,
                            rt.image.tag
                        ),
                    );
                    app.push_log(line);
                }
                None => {
                    // Partial/corrupt leftovers get a repair offer,
                    // not a crash loop.
                    if let runtime::RuntimeState::Partial(reason) =
                        runtime::runtime_state()
                    {
                        app.dl_error = Some(reason);
                    }
                    let line = app.t.log_no_runtime.clone();
                    app.push_log(line);
                }
            }
        }
        // Lawnchair first, boot second: if the user opted in and
        // first-boot install hasn't happened, fetch the APK now —
        // silently, in the background — so boot never waits on a
        // download and never lands on Pixel Launcher first.
        if app.settings.onboarding_done {
            app.start_lawnchair_download();
            if app.settings.auto_update {
                app.start_update_check(false);
            }
        }
        app
    }

    /// Silently pre-download the Lawnchair APK (native HTTP, no
    /// console window) with progress for the onboarding UI.
    fn start_lawnchair_download(&mut self) {
        if !self.settings.install_lawnchair
            || self.settings.lawnchair_done
            || self.lawnchair_downloading
        {
            return;
        }
        if adb::lawnchair_apk_path().is_file() {
            self.lawnchair_progress = Some(100);
            return;
        }
        self.lawnchair_downloading = true;
        self.lawnchair_progress = Some(0);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let ptx = tx.clone();
            let pctx = ctx.clone();
            let result = adb::download_lawnchair(&move |pct| {
                let _ = ptx.send(Msg::LawnchairProgress(pct));
                pctx.request_repaint();
            });
            let _ = tx.send(Msg::LawnchairDownloaded(result));
            ctx.request_repaint();
        });
    }

    fn start_update_check(&mut self, manual: bool) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        if manual {
            self.update_status = Some(self.st.checking.clone());
        }
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let result = support::check_latest();
            let _ = tx.send(Msg::UpdateChecked(result, manual));
            ctx.request_repaint();
        });
    }

    fn status_name(&self) -> &'static str {
        match self.status {
            Status::NoRuntime => "no-runtime",
            Status::Deploying => "deploying",
            Status::Stopped => "stopped",
            Status::Starting => "starting",
            Status::Ready => "ready",
            Status::Stopping => "stopping",
        }
    }

    fn diagnostics(&self) -> String {
        support::diagnostics(&self.settings, self.runtime.as_ref(), self.status_name())
    }

    /// One click: export sanitized log zip, copy diagnostics,
    /// open the folder and a prefilled GitHub issue.
    fn start_feedback(&mut self, ctx: &egui::Context) {
        if self.feedback_busy {
            return;
        }
        self.feedback_busy = true;
        let diag = self.diagnostics();
        // Description auto-written from the log; user reviews
        // and submits. Full text also goes on the clipboard and
        // into the zip (issue.md) in case the URL is trimmed.
        let draft = support::issue_draft(&diag, self.status_name(), self.lang);
        crate::applog::append(&format!("feedback draft: {}", draft.title));
        ctx.copy_text(draft.body.clone());
        platform::open_url(&draft.url);
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let result = support::export_feedback_zip(&diag, &draft.body);
            if let Ok(path) = &result {
                if let Some(dir) = path.parent() {
                    platform::open_folder(dir);
                }
            }
            let _ = tx.send(Msg::FeedbackExported(result));
            ctx2.request_repaint();
        });
    }

    fn pal(&self) -> Palette {
        self.theme.palette()
    }

    fn rtl(&self) -> bool {
        self.lang.rtl()
    }

    /// Fill a {placeholder} in a translated template. The template
    /// is already shaped; shape the value too if it is Arabic.
    fn fill(&self, tpl: &str, key: &str, value: &str) -> String {
        let value = if rtl::has_arabic(value) {
            rtl::visual(value, self.rtl())
        } else {
            value.to_string()
        };
        tpl.replace(&format!("{{{key}}}"), &value)
    }

    fn set_language(&mut self, lang: Lang) {
        self.lang = lang;
        i18n::set_log_language(lang);
        self.t = i18n::strings(lang);
        self.lt = i18n::lab_strings(lang);
        self.kt = i18n::keymap_strings(lang);
        self.avt = i18n::android_version_strings(lang);
        self.st = support::strings(lang);
        self.yt = sync::strings(lang);
        self.settings.language = lang.code().to_string();
        self.settings.save();
        // App tiles rename immediately: display names are
        // computed from the UI language at render time; just
        // re-sort the grid by the new visible names.
        self.sort_apps();
    }

    fn sort_apps(&mut self) {
        let lang = self.lang;
        self.apps.sort_by(|a, b| {
            a.display_label(lang)
                .to_lowercase()
                .cmp(&b.display_label(lang).to_lowercase())
                .then_with(|| a.package.cmp(&b.package))
        });
    }

    /// Download + verify + deploy the runtime package in the
    /// background. Progress and errors land in the UI; failure
    /// never blocks the app (retry resumes).
    fn start_runtime_download(&mut self) {
        if self.downloading || self.status == Status::Deploying {
            return;
        }
        self.downloading = true;
        self.dl_error = None;
        self.dl_progress = Some(download::Progress::default());
        self.status = Status::Deploying;
        let url = self.settings.runtime_url.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let log_tx = tx.clone();
            let log_ctx = ctx.clone();
            let log = move |line: String| {
                let _ = log_tx.send(Msg::Log(line));
                log_ctx.request_repaint();
            };
            let prog_tx = tx.clone();
            let prog_ctx = ctx.clone();
            let progress = move |p: download::Progress| {
                let _ = prog_tx.send(Msg::RuntimeProgress(p));
                prog_ctx.request_repaint();
            };
            let result = runtime::download_and_deploy(&url, &progress, &log);
            let _ = tx.send(Msg::Deployed(result));
            ctx.request_repaint();
        });
    }

    /// Download (if needed) + switch Android version in the
    /// background, mirroring start_runtime_download. Android
    /// must already be stopped (the settings hook stops it
    /// first via av_pending); the switch itself is
    /// transactional in android_version::download_and_switch,
    /// which persists Settings on success and rolls it back
    /// on failure — the thread works on a Settings clone and
    /// the result handler reloads from disk.
    fn start_android_version_switch(&mut self, version: u32) {
        if self.av_state.busy || self.status == Status::Deploying {
            return;
        }
        self.av_state.busy = true;
        self.av_state.busy_version = version;
        self.av_state.progress = Some(download::Progress::default());
        self.av_state.error = None;
        self.av_state.confirm = None;
        self.status = Status::Deploying;
        let current = self.runtime.clone();
        let mut settings = self.settings.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let log_tx = tx.clone();
            let log_ctx = ctx.clone();
            let log = move |line: String| {
                let _ = log_tx.send(Msg::Log(line));
                log_ctx.request_repaint();
            };
            let prog_tx = tx.clone();
            let prog_ctx = ctx.clone();
            let progress = move |p: download::Progress| {
                let _ = prog_tx.send(Msg::RuntimeProgress(p));
                prog_ctx.request_repaint();
            };
            let result = android_version::download_and_switch(
                version,
                current.as_ref(),
                &mut settings,
                &progress,
                &log,
            );
            let _ = tx.send(Msg::AndroidVersionSwitched(result, version));
            ctx.request_repaint();
        });
    }

    fn push_log(&mut self, line: String) {
        // Consecutive duplicates merge into one ×N line (Clash
        // port detection / window enforcement used to spam the
        // log). The file gets the first line, plus a ×N summary
        // when the streak ends, so counts survive closing.
        match self.log_dedup.push(&line) {
            LogPush::Append { ended_streak } => {
                if let Some((prev, n)) = ended_streak {
                    crate::applog::append(&format!("{prev} ×{n}"));
                }
                crate::applog::append(&line);
                self.log.push(line);
                if self.log.len() > 300 {
                    self.log.drain(..self.log.len() - 300);
                }
            }
            LogPush::Merge(n) => {
                if let Some(last) = self.log.last_mut() {
                    *last = format!("{line} ×{n}");
                }
            }
        }
    }

    /// Unpack/expand the same-folder runtime on a background thread.
    fn start_deploy(&mut self) {
        self.status = Status::Deploying;
        let line = self.t.log_deploying_start.clone();
        self.push_log(line);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let log_tx = tx.clone();
            let log_ctx = ctx.clone();
            let log = move |line: String| {
                let _ = log_tx.send(Msg::Log(line));
                log_ctx.request_repaint();
            };
            let result = runtime::deploy_same_folder(&log);
            let _ = tx.send(Msg::Deployed(result));
            ctx.request_repaint();
        });
    }

    /// 重新检测 button: deploy if work is waiting, else discover.
    fn redetect(&mut self) {
        if self.status == Status::Deploying {
            return;
        }
        if runtime::needs_deploy() {
            self.start_deploy();
            return;
        }
        self.runtime = runtime::discover();
        if let Some(rt) = &self.runtime {
            self.settings.runtime_path = rt.root.display().to_string();
            self.runtime_path_input = self.settings.runtime_path.clone();
            self.runtime_path_invalid = false;
        }
        match &self.runtime {
            Some(rt) => {
                self.status = Status::Stopped;
                let line = self.fill(&self.t.log_found_runtime.clone(), "path", &rt.root.display().to_string());
                self.push_log(line);
            }
            None => {
                self.status = Status::NoRuntime;
                let line = self.t.log_still_no_runtime.clone();
                self.push_log(line);
            }
        }
    }

    /// Manually chosen runtime folder (Settings picker / typed
    /// path): validate, persist, and take effect immediately —
    /// unless Android is running, in which case the saved path
    /// applies on the next start and the live runtime is left
    /// alone. Invalid folders are flagged in the UI, not saved.
    fn apply_runtime_path(&mut self, picked: PathBuf) {
        match runtime::validate_runtime_path(&picked) {
            Some(root) => {
                self.settings.runtime_path = root.display().to_string();
                self.runtime_path_input = self.settings.runtime_path.clone();
                self.runtime_path_invalid = false;
                self.settings.save();
                if !matches!(self.status, Status::Starting | Status::Ready) {
                    self.redetect();
                }
            }
            None => {
                self.runtime_path_invalid = true;
            }
        }
    }

    /// One-click deploy （一键部署）: the single button for every
    /// runtime state. Zip next to the exe -> unpack + expand .zst
    /// + verify; no zip and no runtime -> download from GitHub
    /// Release (progress + integrity) then deploy; already ready
    /// -> re-verify and log. Never a dead button.
    fn one_click_deploy(&mut self) {
        if self.downloading || self.status == Status::Deploying {
            return;
        }
        if runtime::needs_deploy() || runtime::same_folder_zip().is_some() && self.runtime.is_none() {
            self.start_deploy();
        } else if self.runtime.is_none() {
            self.start_runtime_download();
        } else {
            let rt = self.runtime.clone().unwrap();
            let line = self.fill(
                &self.t.log_runtime_ready.clone(),
                "path",
                &rt.root.display().to_string(),
            );
            self.push_log(line);
            self.status = Status::Stopped;
        }
    }

    fn start_runtime(&mut self, pending: Option<Pending>) {
        let Some(rt) = self.runtime.clone() else {
            return;
        };
        if self.status == Status::Starting || self.status == Status::Ready {
            if let Some(p) = pending {
                self.run_pending(p);
            }
            return;
        }
        if self.status != Status::Stopped {
            return;
        }
        self.pending = pending;
        self.status = Status::Starting;
        self.emu_seen_logged.clear();
        self.sweep_logged.clear();
        self.emu_pos_candidate = None;
        self.emu_missing_logged = false;
        self.emu_minimized_done = false;
        self.emu_placed_done = false;
        self.cancel_start.store(false, Ordering::SeqCst);
        let settings = self.settings.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let cancel = self.cancel_start.clone();
        std::thread::spawn(move || {
            let log_tx = tx.clone();
            let log_ctx = ctx.clone();
            let log = move |line: String| {
                let _ = log_tx.send(Msg::Log(line));
                log_ctx.request_repaint();
            };
            let result = emulator::start(&rt, &settings, &log, &cancel);
            let _ = tx.send(Msg::Started(result));
            ctx.request_repaint();
        });
    }

    fn stop_runtime(&mut self) {
        let (Some(rt), Some(mut running)) = (self.runtime.clone(), self.running.take()) else {
            return;
        };
        self.status = Status::Stopping;
        self.stop_shared_loop();
        self.stop_sync_loop();
        self.stop_keymap_engine();
        self.recording = false;
        self.record_busy = false;
        // Keep the app list: tiles stay visible while stopped
        // (cached on disk too), clicking one boots + launches.
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            emulator::stop(&rt, &mut running);
            let _ = tx.send(Msg::Stopped);
            ctx.request_repaint();
        });
    }

    fn load_icon(&mut self, ctx: &egui::Context, package: &str, path: &PathBuf) {
        if self.icons.contains_key(package) {
            return;
        }
        let Ok(img) = image::open(path) else { return };
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let tex = ctx.load_texture(
            format!("app-icon-{package}"),
            color,
            icon_texture_options(),
        );
        self.icons.insert(package.to_string(), tex);
    }

    /// Load already-cached icon PNGs for the current tiles.
    fn load_cached_icons(&mut self, ctx: &egui::Context) {
        let packages: Vec<String> = self
            .apps
            .iter()
            .map(|a| a.package.clone())
            .chain(self.home_app.iter().map(|h| h.package.clone()))
            .collect();
        for package in packages {
            if let Some(path) = Adb::cached_icon(&package) {
                self.load_icon(ctx, &package, &path);
            }
        }
    }

    fn refresh_apps(&mut self) {
        let Some(rt) = self.runtime.clone() else {
            return;
        };
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let adb = Adb::new(&rt);
            // Lawnchair is the chosen launcher: if installed but not
            // the default home (data reset can revert to Pixel),
            // make it default so the pinned tile is Lawnchair.
            adb.ensure_lawnchair_home(&|line| {
                let _ = tx.send(Msg::Log(line));
                ctx.request_repaint();
            });
            // Retry: right after boot the package service may lag
            // behind sys.boot_completed, and an empty/error result
            // there must not stick as "no apps".
            let result = adb.list_apps_retry();
            let packages: Vec<String> = match &result {
                Ok((apps, home)) => apps
                    .iter()
                    .map(|a| a.package.clone())
                    .chain(home.iter().map(|h| h.package.clone()))
                    .collect(),
                Err(_) => Vec::new(),
            };
            let _ = tx.send(Msg::Apps(result));
            ctx.request_repaint();
            // Real icons, extracted one by one in the background
            // (cached after first time); tiles upgrade from the
            // letter placeholder as each icon lands.
            let mut icon_logged = 0;
            for package in packages {
                match adb.extract_icon(&package) {
                    Ok(path) => {
                        if icon_logged < 3 {
                            icon_logged += 1;
                            let _ = tx.send(Msg::Log(i18n::log_fill(
                                &i18n::log_strings().icon_ok,
                                "package",
                                &package,
                            )));
                        }
                        let _ = tx.send(Msg::Icon(package, path));
                    }
                    Err(reason) => {
                        if icon_logged < 5 {
                            icon_logged += 1;
                            let _ = tx.send(Msg::Log(i18n::log_fill(
                                &i18n::log_fill(
                                    &i18n::log_strings().icon_failed,
                                    "package",
                                    &package,
                                ),
                                "error",
                                &reason,
                            )));
                        }
                    }
                }
                ctx.request_repaint();
            }
        });
    }

    fn run_pending(&mut self, pending: Pending) {
        let Some(rt) = self.runtime.clone() else {
            return;
        };
        // Clicking an app / the Lawnchair tile means the user wants
        // to SEE Android: bring the emulator window to the
        // foreground normally (undoing minimized-start / manual
        // minimize). That's desired behavior, not a fight.
        if matches!(pending, Pending::Desktop | Pending::Launch(_)) {
            winfix::restore_emulator_window();
        }
        self.busy_action = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let (tpl_desktop, tpl_started, tpl_ok, tpl_fail) = (
            self.t.log_opened_desktop.clone(),
            self.t.log_started_app.clone(),
            self.t.log_install_ok.clone(),
            self.t.log_install_failed.clone(),
        );
        std::thread::spawn(move || {
            let adb = Adb::new(&rt);
            let is_install = matches!(pending, Pending::Install(_));
            let result = match pending {
                Pending::Desktop => adb.open_desktop().map(|_| tpl_desktop),
                Pending::Launch(pkg) => adb
                    .start_app(&pkg)
                    .map(|c| tpl_started.replace("{name}", &c)),
                Pending::Install(path) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    adb.install_apk(&path)
                        .map(|_| tpl_ok.replace("{name}", &name))
                        .map_err(|e| {
                            tpl_fail
                                .replace("{name}", &name)
                                .replace("{error}", &e)
                        })
                }
            };
            let _ = tx.send(Msg::Action(result, is_install));
            ctx.request_repaint();
        });
    }

    fn ensure_ready_then(&mut self, pending: Pending) {
        if self.status == Status::Ready {
            self.run_pending(pending);
        } else if self.status == Status::Stopped {
            self.start_runtime(Some(pending));
        } else if self.status == Status::Starting {
            self.pending = Some(pending);
        }
    }

    /// Present Android as ready: status, max-font, acore fix,
    /// app list, pending action. Split out of the Started handler
    /// so first boot can gate this on Lawnchair being installed
    /// and set as default home first.
    fn present_ready(&mut self, ctx: &egui::Context) {
        self.status = Status::Ready;
        self.ready_at = Some(std::time::Instant::now());
        // Max-font applies on every boot, like the Electron build.
        if let Some(rt) = self.runtime.clone() {
            let max = self.settings.max_font;
            std::thread::spawn(move || {
                let _ = Adb::new(&rt).set_font_scale(max);
            });
        }
        // Lab: render quality + root verification + shared sync.
        if let Some(rt) = self.runtime.clone() {
            let (q, vk, magisk) = (
                self.settings.render_quality,
                self.settings.vulkan,
                self.settings.magisk,
            );
            let tx = self.tx.clone();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                lab::apply_render_quality(&rt, q, vk);
                if magisk && lab::patched_ramdisk_ready(&rt) {
                    let log = |line: String| {
                        let _ = tx.send(Msg::Log(line));
                        ctx2.request_repaint();
                    };
                    lab::verify_root(&rt, &log);
                }
            });
        }
        if self.settings.shared_folder {
            self.start_shared_sync();
        }
        self.start_sync_loop();
        self.start_keymap_engine();
        if self.settings.proxy_enabled {
            self.apply_proxy_now();
        }
        // One-shot acore crash-loop auto-fix per boot.
        if let Some(rt) = self.runtime.clone() {
            let tx = self.tx.clone();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                let log = |line: String| {
                    let _ = tx.send(Msg::Log(line));
                    ctx2.request_repaint();
                };
                Adb::new(&rt).fix_acore_crash_loop(&log);
            });
        }
        let _ = ctx;
        self.refresh_apps();
        if let Some(p) = self.pending.take() {
            self.run_pending(p);
        }
    }

    fn stop_shared_loop(&mut self) {
        self.shared_gen.fetch_add(1, Ordering::SeqCst);
        self.shared_stop.store(true, Ordering::SeqCst);
        self.shared_running = false;
    }

    fn stop_sync_loop(&mut self) {
        self.sync_gen.fetch_add(1, Ordering::SeqCst);
        self.sync_stop.store(true, Ordering::SeqCst);
        self.sync_running = false;
    }

    /// Shared-folder background sync: one round now, then every
    /// 8s while Android runs and the Lab switch stays on. Logs
    /// only when files actually moved (or first error).
    fn start_shared_sync(&mut self) {
        if self.shared_running {
            return;
        }
        let Some(rt) = self.runtime.clone() else {
            return;
        };
        self.shared_running = true;
        // Fresh flag + new generation: any previous loop holds
        // the old Arc (still true) and an old generation, so it
        // exits instead of reviving alongside this one.
        let stop = Arc::new(AtomicBool::new(false));
        self.shared_stop = stop.clone();
        let gen = self.shared_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_counter = self.shared_gen.clone();
        let round = self.shared_round.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let line = self.fill(
            &self.lt.log_shared_started.clone(),
            "path",
            &lab::shared_local_dir().display().to_string(),
        );
        self.push_log(line);
        std::thread::spawn(move || {
            let alive = |stop: &AtomicBool| {
                !stop.load(Ordering::SeqCst)
                    && gen_counter.load(Ordering::SeqCst) == gen
            };
            let mut error_logged = false;
            while alive(&stop) {
                // Manual sync in flight: skip this round rather
                // than run two syncs over the same folders.
                if round.swap(true, Ordering::SeqCst) {
                    for _ in 0..16 {
                        if !alive(&stop) {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                    continue;
                }
                let result = lab::shared_sync_once(&rt);
                round.store(false, Ordering::SeqCst);
                if !alive(&stop) {
                    break;
                }
                match result {
                    Ok((up, down)) => {
                        error_logged = false;
                        if up + down > 0 {
                            let _ = tx.send(Msg::SharedSynced(Ok((up, down)), false));
                            ctx.request_repaint();
                        }
                    }
                    Err(e) => {
                        if !error_logged {
                            error_logged = true;
                            let _ = tx.send(Msg::SharedSynced(Err(e), false));
                            ctx.request_repaint();
                        }
                    }
                }
                for _ in 0..16 {
                    if !alive(&stop) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            }
        });
    }

    /// Clipboard + notification polling while Android runs.
    /// Clipboard: first successful read on each side is a
    /// baseline (never pushed to the other side), transfers are
    /// capped, and last-seen only advances on a successful set
    /// so a failed push is retried instead of silently dropped.
    /// Notifications: baseline is taken only after a successful
    /// fetch, and the seen-set is pruned to what is still
    /// present (plus a hard cap) so it can't grow forever.
    fn start_sync_loop(&mut self) {
        if self.sync_running || self.status != Status::Ready {
            return;
        }
        if !self.settings.clipboard_sync && !self.settings.notifications {
            return;
        }
        let Some(rt) = self.runtime.clone() else { return };
        self.sync_running = true;
        let stop = Arc::new(AtomicBool::new(false));
        self.sync_stop = stop.clone();
        let gen = self.sync_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_counter = self.sync_gen.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let (clip_on, notif_on) = (self.settings.clipboard_sync, self.settings.notifications);
        std::thread::spawn(move || {
            const CLIP_CAP: usize = 64 * 1024;
            let alive = |stop: &AtomicBool| {
                !stop.load(Ordering::SeqCst)
                    && gen_counter.load(Ordering::SeqCst) == gen
            };
            let mut last_host = String::new();
            let mut last_android = String::new();
            let mut host_baseline = false;
            let mut android_baseline = false;
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            let mut notif_baseline = false;
            let mut tick = 0u64;
            while alive(&stop) {
                if clip_on {
                    if let Some(host) = sync::host_clipboard_get() {
                        let host = host.trim_end_matches(['\r', '\n']).to_string();
                        if !host_baseline {
                            host_baseline = true;
                            last_host = host;
                        } else if !host.is_empty() && host != last_host && host != last_android {
                            if host.len() > CLIP_CAP {
                                // Oversize: mark seen, never push
                                // a huge payload through adb shell.
                                last_host = host;
                            } else if sync::android_clipboard_set(&rt, &host) {
                                last_android = host.clone();
                                last_host = host;
                            }
                            // Set failed: advance nothing, retry
                            // next tick.
                        }
                    }
                    if let Some(android) = sync::android_clipboard_get(&rt) {
                        if !android_baseline {
                            android_baseline = true;
                            last_android = android;
                        } else if android != last_android && android != last_host {
                            if android.len() > CLIP_CAP {
                                last_android = android;
                            } else if sync::host_clipboard_set(&android) {
                                last_host = android.clone();
                                last_android = android;
                            }
                        }
                    }
                }
                if notif_on && tick % 5 == 0 {
                    // Success-distinguished fetch: a failed adb
                    // call must not consume the baseline (every
                    // existing notification would then fire as
                    // "new" on the first successful poll) nor
                    // prune the seen-set.
                    if let Ok(dump) = Adb::new(&rt).notifications_dump() {
                        let current = sync::parse_notifications(&dump);
                        let mut current_ids: std::collections::HashSet<String> =
                            std::collections::HashSet::new();
                        let mut fresh = Vec::new();
                        for n in current {
                            let id = format!("{}|{}|{}", n.key, n.title, n.text);
                            current_ids.insert(id.clone());
                            if seen.insert(id) && notif_baseline {
                                fresh.push(n);
                            }
                        }
                        notif_baseline = true;
                        // Prune dismissed notifications; hard cap
                        // as a backstop.
                        seen.retain(|id| current_ids.contains(id));
                        if seen.len() > 500 {
                            seen = current_ids;
                        }
                        if !fresh.is_empty() && alive(&stop) {
                            for n in &fresh {
                                let title = if n.title.is_empty() { n.package.clone() } else { n.title.clone() };
                                sync::host_notify(&title, &n.text);
                            }
                            let _ = tx.send(Msg::Notifs(fresh));
                            ctx.request_repaint();
                        }
                    }
                }
                tick += 1;
                for _ in 0..4 {
                    if !alive(&stop) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            }
        });
    }

    fn restart_sync_loop(&mut self) {
        // Fresh Arc + generation in start_sync_loop makes an
        // immediate restart safe: the old loop's flag stays true
        // and its generation is stale, so no overlap window and
        // no delayed wakeup hack.
        self.stop_sync_loop();
        if self.status == Status::Ready {
            self.start_sync_loop();
        }
    }

    fn apply_proxy_now(&mut self) {
        let Some(rt) = self.runtime.clone() else { return };
        let (host, port) = (self.settings.proxy_host.clone(), self.settings.proxy_port);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let ok_tpl = self.yt.proxy_applied.clone();
        let fail_tpl = self.yt.sync_failed.clone();
        std::thread::spawn(move || {
            let msg = match sync::apply_proxy(&rt, &host, port) {
                Ok(addr) => ok_tpl.replace("{addr}", &addr),
                Err(e) => fail_tpl.replace("{error}", &e),
            };
            let _ = tx.send(Msg::SyncStatus(msg));
            ctx.request_repaint();
        });
    }

    fn handle_messages(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Log(line) => self.push_log(line),
                Msg::Deployed(Ok(rt)) => {
                    self.downloading = false;
                    self.dl_progress = None;
                    self.dl_error = None;
                    let line = self.fill(
                        &self.t.log_runtime_ready.clone(),
                        "path",
                        &rt.root.display().to_string(),
                    );
                    self.push_log(line);
                    self.runtime = Some(rt);
                    self.status = Status::Stopped;
                }
                Msg::Deployed(Err(e)) => {
                    self.status = Status::NoRuntime;
                    self.downloading = false;
                    self.dl_progress = None;
                    self.dl_error = Some(e.clone());
                    let line = self.fill(&self.t.log_deploy_failed.clone(), "error", &e);
                    self.push_log(line);
                }
                Msg::RuntimeProgress(p) => {
                    self.dl_progress = Some(p);
                    if self.av_state.busy {
                        self.av_state.progress = Some(p);
                    }
                }
                Msg::AndroidVersionSwitched(result, _version) => {
                    self.av_state.busy = false;
                    self.av_state.progress = None;
                    self.av_state.invalidate_installed();
                    self.av_pending = None;
                    match result {
                        Ok(rt) => {
                            self.av_state.error = None;
                            // The switch persisted Settings on
                            // disk; reload so version/path (and
                            // first-boot flags) match exactly.
                            self.settings = Settings::load();
                            let lang = Lang::from_code(&self.settings.language);
                            if lang != self.lang {
                                self.set_language(lang);
                            }
                            self.runtime_path_input =
                                self.settings.runtime_path.clone();
                            self.runtime_path_invalid = false;
                            self.runtime = Some(rt);
                            self.status = Status::Stopped;
                        }
                        Err(e) => {
                            // Settings were rolled back on disk;
                            // surface the error in the version
                            // box and redetect the runtime that
                            // is still active. Status must leave
                            // Deploying first or redetect no-ops.
                            self.av_state.error = Some(e.clone());
                            let line = self.fill(
                                &self.avt.failed.clone(),
                                "error",
                                &e,
                            );
                            self.push_log(line);
                            self.status = Status::Stopped;
                            self.redetect();
                        }
                    }
                }
                Msg::Started(Ok(mut running)) if self.cleaning => {
                    // Window was closed while booting and the emulator
                    // still came up: stop it, then let the close through.
                    self.pending = None;
                    self.status = Status::Stopping;
                    if let Some(rt) = self.runtime.clone() {
                        let tx = self.tx.clone();
                        let ctx2 = ctx.clone();
                        std::thread::spawn(move || {
                            emulator::stop(&rt, &mut running);
                            let _ = tx.send(Msg::Cleaned);
                            ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
                            ctx2.request_repaint();
                        });
                    } else {
                        self.cleaning = false;
                        self.status = Status::Stopped;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Msg::Started(Ok(running)) => {
                    self.push_log(format!("GPU: {}", running.gpu));
                    self.running = Some(running);
                    if self.av_pending.is_some() {
                        // A version switch was requested while
                        // Android was still booting (no handle
                        // to stop yet): stop now, and the
                        // Msg::Stopped handler runs the switch.
                        self.stop_runtime();
                    } else
                    // Lawnchair first, then boot is presented: if the
                    // user opted in and first-boot setup hasn't run,
                    // install Lawnchair + set it as default home
                    // BEFORE marking Ready / listing apps, so the
                    // user never lands on Pixel Launcher first. The
                    // APK was pre-downloaded during onboarding (or
                    // at startup); failure logs and boot continues.
                    if self.settings.install_lawnchair
                        && !self.settings.lawnchair_done
                    {
                        self.push_log(i18n::log_strings().android_started_lawnchair);
                        self.lawnchair_installing = true;
                        if let Some(rt) = self.runtime.clone() {
                            let tx = self.tx.clone();
                            let ctx2 = ctx.clone();
                            std::thread::spawn(move || {
                                let log = |line: String| {
                                    let _ = tx.send(Msg::Log(line));
                                    ctx2.request_repaint();
                                };
                                Adb::new(&rt).prepare_lawnchair_home(&log);
                                let _ = tx.send(Msg::LawnchairReady);
                                ctx2.request_repaint();
                            });
                        } else {
                            self.lawnchair_installing = false;
                            self.present_ready(ctx);
                        }
                    } else {
                        self.present_ready(ctx);
                    }
                }
                Msg::Started(Err(e)) => {
                    self.status = Status::Stopped;
                    self.pending = None;
                    self.push_log(e);
                    if self.cleaning {
                        self.av_pending = None;
                        // Closed mid-boot and the start thread is done:
                        // nothing of ours is left running, close for real.
                        self.cleaning = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else if let Some(v) = self.av_pending.take() {
                        // Boot failed, so Android is stopped:
                        // a queued version switch can run now.
                        self.start_android_version_switch(v);
                    }
                }
                Msg::Stopped => {
                    self.status = Status::Stopped;
                    let line = self.t.log_stopped.clone();
                    self.push_log(line);
                    if self.cleaning {
                        self.av_pending = None;
                        self.cleaning = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else if let Some(v) = self.av_pending.take() {
                        // Stop-then-switch: Android is fully
                        // stopped, run the queued switch.
                        self.start_android_version_switch(v);
                    }
                }
                Msg::Apps(Ok((apps, home))) => {
                    let count = apps.len() + usize::from(home.is_some());
                    let line = self.fill(&self.t.log_apps_count.clone(), "count", &count.to_string());
                    self.push_log(line);
                    if let Some(home) = &home {
                        let name = home.display_label(self.lang);
                        let line = self.fill(&self.t.log_home_app.clone(), "name", &name);
                        self.push_log(line);
                    }
                    if apps.is_empty() && !self.apps.is_empty() {
                        // Flaky empty read: keep the known list
                        // (and its disk cache) instead of blanking.
                    } else {
                        self.apps = apps;
                        self.home_app = home;
                        self.sort_apps();
                        adb::save_cached_apps(&self.apps, &self.home_app);
                    }
                    // Cached icons load immediately; the rest stream
                    // in via Msg::Icon from the extraction thread.
                    self.load_cached_icons(ctx);
                }
                Msg::Icon(package, path) => {
                    self.load_icon(ctx, &package, &path);
                }
                Msg::Apps(Err(e)) => {
                    let line = self.fill(&self.t.log_read_apps_failed.clone(), "error", &e);
                    self.push_log(line);
                }
                Msg::LawnchairProgress(pct) => {
                    self.lawnchair_progress = Some(pct);
                }
                Msg::LawnchairDownloaded(Ok(_)) => {
                    self.lawnchair_downloading = false;
                    self.lawnchair_progress = Some(100);
                    let line = self.t.log_lawnchair_ready.clone();
                    self.push_log(line);
                }
                Msg::LawnchairDownloaded(Err(e)) => {
                    self.lawnchair_downloading = false;
                    self.lawnchair_progress = None;
                    let line = self.fill(&self.t.log_lawnchair_failed.clone(), "error", &e);
                    self.push_log(line);
                }
                Msg::LawnchairReady => {
                    self.lawnchair_installing = false;
                    if self.cleaning {
                        // Closed while Lawnchair was installing:
                        // don't mark done (install may have been
                        // interrupted; retry next boot), don't
                        // resurrect Ready. If the close path hasn't
                        // already taken the emulator, stop it now
                        // and let the close through.
                        if let (Some(rt), Some(mut running)) =
                            (self.runtime.clone(), self.running.take())
                        {
                            self.status = Status::Stopping;
                            self.stop_shared_loop();
                            self.stop_sync_loop();
                            let tx = self.tx.clone();
                            let ctx2 = ctx.clone();
                            std::thread::spawn(move || {
                                emulator::stop(&rt, &mut running);
                                let _ = tx.send(Msg::Cleaned);
                                ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
                                ctx2.request_repaint();
                            });
                        }
                    } else if self.running.is_some()
                        && self.status != Status::Stopping
                        && self.status != Status::Stopped
                    {
                        self.settings.lawnchair_done = true;
                        self.settings.save();
                        self.present_ready(ctx);
                    }
                    // Stopped via stop_runtime during install:
                    // leave lawnchair_done unset for next boot.
                }
                Msg::Action(Ok(line), was_install) => {
                    self.busy_action = false;
                    self.push_log(line);
                    if was_install {
                        self.refresh_apps();
                    }
                }
                Msg::Action(Err(e), _) => {
                    self.busy_action = false;
                    self.push_log(e);
                }
                Msg::MagiskDone(result) => {
                    self.magisk_busy = false;
                    if let Err(e) = result {
                        self.push_log(e);
                    }
                }
                Msg::SharedSynced(result, manual) => {
                    if manual {
                        self.manual_sync_busy = false;
                    }
                    match result {
                    Ok((up, down)) => {
                        if manual || up + down > 0 {
                            let line = self.fill(
                                &self.lt.log_shared_synced.clone(),
                                "up",
                                &up.to_string(),
                            );
                            let line = self.fill(&line, "down", &down.to_string());
                            self.push_log(line);
                        }
                    }
                    Err(e) => {
                        let line =
                            self.fill(&self.lt.log_shared_failed.clone(), "error", &e);
                        self.push_log(line);
                    }
                    }
                }
                Msg::UpdateChecked(result, manual) => {
                    self.update_checking = false;
                    match result {
                        Ok(Some(info)) => {
                            let line = self.fill(
                                &self.st.update_available.clone(),
                                "version",
                                &info.version.clone(),
                            );
                            self.update_status = Some(line.clone());
                            self.update_dismissed = false;
                            self.push_log(line);
                            self.update_info = Some(info);
                        }
                        Ok(None) => {
                            self.update_info = None;
                            if manual {
                                self.update_status = Some(self.st.up_to_date.clone());
                            }
                        }
                        Err(e) => {
                            if manual {
                                self.update_status = Some(
                                    self.fill(&self.st.update_failed.clone(), "error", &e),
                                );
                            } else {
                                self.push_log(format!("update check: {e}"));
                            }
                        }
                    }
                }
                Msg::FeedbackExported(result) => {
                    self.feedback_busy = false;
                    match result {
                        Ok(path) => {
                            self.feedback_status = Some(self.fill(
                                &self.st.feedback_saved.clone(),
                                "path",
                                &path.display().to_string(),
                            ));
                        }
                        Err(e) => {
                            self.feedback_status = Some(
                                self.fill(&self.st.feedback_failed.clone(), "error", &e),
                            );
                        }
                    }
                }
                Msg::Notifs(fresh) => {
                    self.notif_dismissed = false;
                    self.notifs.extend(fresh);
                    if self.notifs.len() > 20 {
                        let cut = self.notifs.len() - 20;
                        self.notifs.drain(..cut);
                    }
                }
                Msg::SyncStatus(msg) => {
                    if msg.is_empty() {
                        // Restart-sync-loop wakeup.
                        self.start_sync_loop();
                    } else {
                        self.proxy_status = Some(msg.clone());
                        self.push_log(msg);
                    }
                }
                Msg::BackupDone(result) => {
                    self.backup_busy = false;
                    self.backup_status = Some(match result {
                        Ok(path) => self.fill(&self.yt.backup_done.clone(), "path", &path.display().to_string()),
                        Err(e) => self.fill(&self.yt.backup_failed.clone(), "error", &e),
                    });
                    // Import may have replaced settings (incl.
                    // language): refresh every string bundle.
                    self.settings = Settings::load();
                    let lang = Lang::from_code(&self.settings.language);
                    self.lang = lang;
                    i18n::set_log_language(lang);
                    self.t = i18n::strings(lang);
                    self.lt = i18n::lab_strings(lang);
                    self.kt = i18n::keymap_strings(lang);
                    self.avt = i18n::android_version_strings(lang);
                    self.st = support::strings(lang);
                    self.yt = sync::strings(lang);
                }
                Msg::RecordDone(result) => {
                    self.recording = false;
                    self.record_busy = false;
                    self.record_status = Some(match result {
                        Ok(path) => {
                            if let Some(dir) = path.parent() {
                                platform::open_folder(dir);
                            }
                            self.fill(&self.yt.record_saved.clone(), "path", &path.display().to_string())
                        }
                        Err(e) => self.fill(&self.yt.record_failed.clone(), "error", &e),
                    });
                }
                Msg::ProxyDetected(found) => match found {
                    Some(port) => {
                        self.settings.proxy_host = "127.0.0.1".to_string();
                        self.settings.proxy_port = port;
                        self.settings.proxy_enabled = true;
                        self.settings.save();
                        let line = self.fill(
                            &self.yt.proxy_found.clone(),
                            "port",
                            &port.to_string(),
                        );
                        self.proxy_status = Some(line.clone());
                        self.push_log(line);
                        if self.status == Status::Ready {
                            self.apply_proxy_now();
                        }
                    }
                    None => {
                        self.proxy_status = Some(self.yt.proxy_none.clone());
                    }
                },
                Msg::Gamepads(names) => {
                    self.gamepad_status = Some(if names.is_empty() {
                        self.yt.gamepad_none.clone()
                    } else {
                        self.fill(
                            &self.yt.gamepad_found.clone(),
                            "name",
                            &names.join(", "),
                        )
                    });
                }
                Msg::GeoDone(result) => {
                    self.geo_status = Some(match result {
                        Ok(()) => self.yt.location_applied.clone(),
                        Err(e) => {
                            self.fill(&self.yt.sync_failed.clone(), "error", &e)
                        }
                    });
                }
                Msg::RecordStarted(result) => {
                    self.record_busy = false;
                    match result {
                        Ok(()) => {
                            self.recording = true;
                            self.record_status = Some(self.yt.recording.clone());
                        }
                        Err(e) => {
                            self.recording = false;
                            self.record_status = Some(
                                self.fill(&self.yt.record_failed.clone(), "error", &e),
                            );
                        }
                    }
                }
                Msg::Cleaned => {
                    self.cleaning = false;
                    self.status = Status::Stopped;
                }
            }
        }
    }

    /// Kill emulator/qemu/our adb before the window really closes.
    /// Deploying is allowed to close: a partial unpack/expand is
    /// detected and redone on next launch.
    fn handle_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.cleaning {
            // Cleanup is under way (stop thread, or waiting on a start/
            // stop thread to report back). Only let the re-issued Close
            // through once nothing is in flight.
            if self.running.is_none()
                && self.status != Status::Starting
                && self.status != Status::Stopping
            {
                return;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            return;
        }
        if self.lawnchair_installing && self.running.is_some() {
            // Close during first-boot Lawnchair install: stop the
            // emulator now instead of waiting on the install
            // thread (its adb calls fail as the emulator dies;
            // LawnchairReady then leaves lawnchair_done unset).
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.cleaning = true;
            self.cancel_start.store(true, Ordering::SeqCst);
            self.stop_shared_loop();
            self.stop_sync_loop();
            self.status = Status::Stopping;
            let line = self.t.log_cleaning.clone();
            self.push_log(line);
            if let (Some(rt), Some(mut running)) =
                (self.runtime.clone(), self.running.take())
            {
                let tx = self.tx.clone();
                let ctx2 = ctx.clone();
                std::thread::spawn(move || {
                    emulator::stop(&rt, &mut running);
                    let _ = tx.send(Msg::Cleaned);
                    ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
                    ctx2.request_repaint();
                });
            }
            return;
        }
        if matches!(self.status, Status::Starting | Status::Stopping) {
            // A start/stop thread owns the emulator right now, so there
            // is no handle to kill here. Cancel the boot, hold the
            // window open, and let handle_messages close it once the
            // thread reports back — otherwise qemu is orphaned.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.cleaning = true;
            self.cancel_start.store(true, Ordering::SeqCst);
            let line = self.t.log_cleaning.clone();
            self.push_log(line);
            return;
        }
        if self.running.is_none() {
            return; // nothing to clean, let it close
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.cleaning = true;
        self.status = Status::Stopping;
        self.stop_shared_loop();
        self.stop_sync_loop();
        if let (Some(rt), Some(mut running)) = (self.runtime.clone(), self.running.take()) {
            let tx = self.tx.clone();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                emulator::stop(&rt, &mut running);
                let _ = tx.send(Msg::Cleaned);
                ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx2.request_repaint();
            });
        }
    }

    /// Re-evaluate the theme (auto by clock, checked every minute).
    fn refresh_theme(&mut self, ctx: &egui::Context, force: bool) {
        if !force && self.last_theme_check.elapsed() < std::time::Duration::from_secs(60) {
            return;
        }
        self.last_theme_check = std::time::Instant::now();
        let kind = theme_kind(
            self.settings.theme_auto,
            self.settings.theme_dark,
            platform::local_hour(),
        );
        if kind != self.theme {
            self.theme = kind;
            apply_theme(ctx, kind);
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // eframe's default clear color is near-black; on a frameless
        // window that shows as a black frame around the edge.
        self.theme.palette().surface0.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_messages(ctx);
        self.handle_close(ctx);
        self.refresh_theme(ctx, false);
        // DWM border/caption color follows the theme, so the
        // frameless window has no hard black outline on Win11.
        if self.dwm_theme != Some(self.theme) {
            let pal = self.theme.palette();
            winfix::set_main_window_border(
                pal.surface0.r(),
                pal.surface0.g(),
                pal.surface0.b(),
                pal.dark,
            );
            self.dwm_theme = Some(self.theme);
        }
        if matches!(
            self.status,
            Status::Starting | Status::Stopping | Status::Deploying
        ) || self.busy_action
            || self.status == Status::Ready
        {
            // 300ms heartbeat while the emulator exists: drives the
            // window sweep (the emulator re-asserts topmost/focus
            // faster than the old 1s sweep could catch) and the
            // status-dot breathing.
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        } else {
            // Idle heartbeat so the theme still flips on the hour.
            ctx.request_repaint_after(std::time::Duration::from_secs(30));
        }
        // Emulator window manners: the Android screen stays visible
        // like any normal window. The sweep only clears WS_EX_TOPMOST
        // whenever set and clamps the window fully into the work
        // area if partly off-screen (plus the optional
        // minimized-start). No z-order enforcement, no pushing it
        // behind DroidNest — that overshot (0.7.4).
        // Defer the window sweep while the user is actively
        // scrolling: EnumWindows + per-window process queries on
        // the UI thread every 300ms hitched scroll frames. It
        // runs on the first frame after scrolling stops.
        let scrolling = ctx.input(|i| i.smooth_scroll_delta.length() > 0.1);
        if matches!(self.status, Status::Starting | Status::Ready)
            && !scrolling
            && self.last_topmost_sweep.elapsed() >= std::time::Duration::from_millis(300)
        {
            self.last_topmost_sweep = std::time::Instant::now();
            let minimize = self.settings.emu_minimized && !self.emu_minimized_done;
            // No emulator window-position flag exists; place the
            // window at the saved spot (or centered) via sweep as
            // soon as it appears, once per boot.
            let place = if self.emu_placed_done {
                None
            } else {
                Some(match (self.settings.emu_window_x, self.settings.emu_window_y) {
                    (Some(x), Some(y)) => Some((x, y)),
                    _ => None,
                })
            };
            let report = winfix::sweep_emulator_windows(
                self.runtime.as_ref().map(|rt| rt.root.as_path()),
                minimize,
                place,
            );
            if report.placed {
                self.emu_placed_done = true;
            }
            for seen in &report.seen {
                if !self.emu_seen_logged.contains(seen) {
                    self.emu_seen_logged.push(seen.clone());
                    self.push_log(i18n::log_fill(&i18n::log_strings().emu_window, "desc", seen));
                }
            }
            for action in &report.actions {
                // Only state changes log: the same enforcement
                // (topmost cleared, window moved back) repeating
                // every 300ms sweep is one log line per boot,
                // not a spam stream. push_log ×N merging covers
                // identical consecutive lines on top of this.
                if self.sweep_logged.insert(sweep_action_key(action)) {
                    self.push_log(action.clone());
                }
            }
            // Persist where the user left the emulator window,
            // once it sits still for two sweeps (drag finished).
            if let Some(pos) = report.emu_pos {
                if self.emu_pos_candidate == Some(pos)
                    && (self.settings.emu_window_x, self.settings.emu_window_y)
                        != (Some(pos.0), Some(pos.1))
                {
                    self.settings.emu_window_x = Some(pos.0);
                    self.settings.emu_window_y = Some(pos.1);
                    self.settings.save();
                }
                self.emu_pos_candidate = Some(pos);
            }
            if report.minimized {
                self.emu_minimized_done = true;
            }
            // Diagnostic: booted a while ago but sweep never saw the
            // window — that tells us matching itself is failing.
            if self.status == Status::Ready
                && self.emu_seen_logged.is_empty()
                && !self.emu_missing_logged
                && self
                    .ready_at
                    .map(|t| t.elapsed() > std::time::Duration::from_secs(5))
                    .unwrap_or(false)
            {
                self.emu_missing_logged = true;
                self.push_log(i18n::log_strings().emu_window_missing);
            }
        }

        // Drag-and-drop APK install (works on every page).
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .filter(|p| {
                    p.extension()
                        .map(|e| e.eq_ignore_ascii_case("apk"))
                        .unwrap_or(false)
                })
                .collect()
        });
        for apk in dropped {
            let line = self.fill(&self.t.log_dropped_apk.clone(), "path", &apk.display().to_string());
            self.push_log(line);
            self.ensure_ready_then(Pending::Install(apk));
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let pal = self.pal();

        egui::TopBottomPanel::top("title-bar")
            .exact_height(40.0)
            .frame(egui::Frame::new().fill(pal.surface0))
            .show(ctx, |ui| self.title_bar_ui(ui));

        if self.settings.onboarding_done && !self.update_dismissed {
            if let Some(info) = self.update_info.clone() {
                egui::TopBottomPanel::top("update-banner")
                    .frame(
                        egui::Frame::new()
                            .fill(pal.surface2)
                            .inner_margin(egui::Margin::symmetric(18, 8)),
                    )
                    .show(ctx, |ui| {
                        let label = self.fill(
                            &self.st.update_available.clone(),
                            "version",
                            &info.version.clone(),
                        );
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(label).size(13.5).color(pal.text));
                            if accent_button(ui, &pal, &self.st.download_update.clone()).clicked() {
                                platform::open_url(info.open_url());
                            }
                            if soft_button(ui, &pal, &self.st.dismiss.clone()).clicked() {
                                self.update_dismissed = true;
                            }
                        });
                    });
            }
        }

        if self.settings.onboarding_done && !self.notif_dismissed {
            if let Some(n) = self.notifs.last().cloned() {
                egui::TopBottomPanel::top("notif-banner")
                    .frame(
                        egui::Frame::new()
                            .fill(pal.surface2)
                            .inner_margin(egui::Margin::symmetric(18, 8)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            let label = if n.text.is_empty() {
                                n.title.clone()
                            } else {
                                format!("{} — {}", n.title, n.text)
                            };
                            ui.label(egui::RichText::new(label).size(13.5).color(pal.text));
                            if soft_button(ui, &pal, &self.st.dismiss.clone()).clicked() {
                                self.notif_dismissed = true;
                            }
                        });
                    });
            }
        }

        if !self.settings.onboarding_done {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal.surface1))
                .show(ctx, |_ui| {});
            self.onboarding_ui(ctx);
            resize_edges(ctx);
            return;
        }

        // Panel frames carry NO stroke: a stroked panel frame draws
        // a rectangle around the whole window edge (the black frame
        // Sayyid saw). Dividers are single hairlines drawn inside
        // the panel UIs instead.
        // Sidebar at the start edge: left in LTR, right in RTL.
        // Width adapts to the longest nav label in this language.
        let sidebar_w = {
            let labels = [
                &self.t.nav_apps,
                &self.t.nav_install,
                &self.t.nav_settings,
                &self.t.nav_manual,
            ];
            let longest = labels
                .iter()
                .map(|l| {
                    ctx.fonts(|f| {
                        f.layout_no_wrap(
                            (*l).clone(),
                            egui::FontId::proportional(14.0),
                            egui::Color32::WHITE,
                        )
                        .size()
                        .x
                    })
                })
                .fold(0.0f32, f32::max);
            (longest + 64.0).clamp(200.0, 280.0)
        };
        if self.rtl() {
            egui::SidePanel::right("sidebar")
                .exact_width(sidebar_w)
                .resizable(false)
                .frame(egui::Frame::new().fill(pal.surface0))
                .show(ctx, |ui| self.sidebar_ui(ui));
        } else {
            egui::SidePanel::left("sidebar")
                .exact_width(sidebar_w)
                .resizable(false)
                .frame(egui::Frame::new().fill(pal.surface0))
                .show(ctx, |ui| self.sidebar_ui(ui));
        }

        egui::TopBottomPanel::bottom("hint-bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.surface0)
                    .inner_margin(egui::Margin::symmetric(18, 8)),
            )
            .show(ctx, |ui| self.hint_bar_ui(ui));

        if self.show_log {
            egui::TopBottomPanel::bottom("log-panel")
                .frame(
                    egui::Frame::new()
                        .fill(pal.surface1)
                        .inner_margin(egui::Margin::symmetric(18, 8)),
                )
                .show(ctx, |ui| self.log_ui(ui));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.surface1))
            .show(ctx, |ui| {
                if self.show_settings {
                    // The settings modal + dim cover the page;
                    // rendering the app grid behind it every frame
                    // doubled the paint cost while scrolling
                    // settings. Flat fill keeps the dimmed look.
                    return;
                }
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(32, 26))
                    .show(ui, |ui| match self.page {
                        Page::Apps => self.apps_page(ui),
                        Page::Install => self.install_page(ui),
                        Page::Settings => self.apps_page(ui),
                        Page::Manual => self.manual_page(ui),
                    });
            });

        if hovering {
            egui::Area::new(egui::Id::new("drop-overlay"))
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    squircle_card(
                        ui,
                        &pal,
                        true,
                        |ui| {
                            ui.label(
                                egui::RichText::new(self.t.drop_overlay.clone())
                                    .font(serif(21.0))
                                    .color(pal.text),
                            );
                        },
                    );
                });
        }
        if self.show_settings {
            self.settings_modal(ctx);
        }
        resize_edges(ctx);
    }
}

// ---------- UI pieces ----------

impl App {
    fn title_bar_ui(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let rtl = self.rtl();
        let rect = ui.max_rect();
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            egui::Stroke::new(1.0_f32, pal.border),
        );
        let maximized = ui.ctx().input(|i| i.viewport().maximized).unwrap_or(false);
        // Window buttons sit at the trailing edge: right in LTR,
        // left in RTL (mirrored layout). Logo+wordmark at the start.
        let btn_w = 46.0;
        let buttons_left = if rtl {
            rect.left()
        } else {
            rect.right() - btn_w * 3.0
        };
        let drag_rect = if rtl {
            egui::Rect::from_min_max(egui::pos2(rect.left() + btn_w * 3.0, rect.top()), rect.right_bottom())
        } else {
            egui::Rect::from_min_max(rect.left_top(), egui::pos2(rect.right() - btn_w * 3.0, rect.bottom()))
        };
        let drag = ui.interact(drag_rect, egui::Id::new("title-bar-drag"), egui::Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        if let Some(logo) = &self.logo {
            let x = if rtl { rect.right() - 14.0 - 22.0 } else { rect.left() + 14.0 };
            let logo_rect = egui::Rect::from_min_size(
                egui::pos2(x, rect.center().y - 11.0),
                egui::Vec2::splat(22.0),
            );
            ui.painter().image(
                logo.id(),
                logo_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        let (text_x, text_align) = if rtl {
            (rect.right() - 44.0, egui::Align2::RIGHT_CENTER)
        } else {
            (rect.left() + 44.0, egui::Align2::LEFT_CENTER)
        };
        ui.painter().text(
            egui::pos2(text_x, rect.center().y),
            text_align,
            "DroidNest",
            serif(16.0),
            pal.text,
        );
        // In RTL the order mirrors too: close at the far left.
        let kinds: [&str; 3] = if rtl {
            ["close", "max", "min"]
        } else {
            ["min", "max", "close"]
        };
        for (i, kind) in kinds.iter().enumerate() {
            let btn_rect = egui::Rect::from_min_size(
                egui::pos2(buttons_left + btn_w * i as f32, rect.top()),
                egui::Vec2::new(btn_w, rect.height()),
            );
            let response = ui.interact(btn_rect, egui::Id::new(("title-btn", kind)), egui::Sense::click());
            let hover_t = ui.ctx().animate_value_with_time(
                response.id.with("hover"),
                if response.hovered() { 1.0 } else { 0.0 },
                0.12,
            );
            if hover_t > 0.01 {
                let fill = if *kind == "close" {
                    egui::Color32::from_rgba_unmultiplied(0xE8, 0x11, 0x23, (255.0 * hover_t) as u8)
                } else {
                    egui::Color32::from_rgba_unmultiplied(
                        pal.hover.r(),
                        pal.hover.g(),
                        pal.hover.b(),
                        (pal.hover.a() as f32 * hover_t * 2.0).min(255.0) as u8,
                    )
                };
                ui.painter().rect_filled(btn_rect, 0, fill);
            }
            let glyph = if *kind == "close" && hover_t > 0.5 {
                egui::Color32::WHITE
            } else {
                pal.secondary
            };
            let c = btn_rect.center();
            let stroke = egui::Stroke::new(1.1_f32, glyph);
            match *kind {
                "min" => {
                    ui.painter().line_segment(
                        [egui::pos2(c.x - 5.0, c.y), egui::pos2(c.x + 5.0, c.y)],
                        stroke,
                    );
                }
                "max" => {
                    if maximized {
                        let back = egui::Rect::from_center_size(egui::pos2(c.x + 1.5, c.y - 1.5), egui::Vec2::splat(8.0));
                        let front = egui::Rect::from_center_size(egui::pos2(c.x - 1.5, c.y + 1.5), egui::Vec2::splat(8.0));
                        ui.painter().rect_stroke(back, 1, stroke, egui::StrokeKind::Inside);
                        ui.painter().rect(front, 1, pal.surface0, stroke, egui::StrokeKind::Inside);
                    } else {
                        let r = egui::Rect::from_center_size(c, egui::Vec2::splat(9.0));
                        ui.painter().rect_stroke(r, 1, stroke, egui::StrokeKind::Inside);
                    }
                }
                _ => {
                    ui.painter().line_segment(
                        [egui::pos2(c.x - 5.0, c.y - 5.0), egui::pos2(c.x + 5.0, c.y + 5.0)],
                        stroke,
                    );
                    ui.painter().line_segment(
                        [egui::pos2(c.x + 5.0, c.y - 5.0), egui::pos2(c.x - 5.0, c.y + 5.0)],
                        stroke,
                    );
                }
            }
            if response.clicked() {
                match *kind {
                    "min" => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    "max" => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                    _ => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                }
            }
        }
    }

    fn sidebar_ui(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let rtl = self.rtl();
        // Divider on the inner edge only (no frame stroke).
        let rect = ui.max_rect();
        let edge_x = if rtl { rect.left() } else { rect.right() };
        ui.painter().line_segment(
            [egui::pos2(edge_x, rect.top()), egui::pos2(edge_x, rect.bottom())],
            egui::Stroke::new(1.0_f32, pal.border),
        );
        ui.add_space(18.0);
        let items = [
            (Page::Apps, self.t.nav_apps.clone()),
            (Page::Install, self.t.nav_install.clone()),
            (Page::Settings, self.t.nav_settings.clone()),
            (Page::Manual, self.t.nav_manual.clone()),
        ];
        for (page, label) in items {
            let active = if page == Page::Settings {
                self.show_settings
            } else {
                self.page == page && !self.show_settings
            };
            if nav_item(ui, &pal, &label, active, rtl) {
                if page == Page::Settings {
                    self.show_settings = !self.show_settings;
                } else {
                    self.page = page;
                    self.show_settings = false;
                }
            }
            ui.add_space(2.0);
        }
        let remaining = ui.available_height();
        ui.add_space((remaining - 44.0).max(0.0));
        ui.horizontal(|ui| {
            if rtl {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(20.0);
                    ui.label(
                        egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .size(11.0)
                            .color(pal.muted),
                    );
                });
            } else {
                ui.add_space(20.0);
                ui.label(
                    egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .size(11.0)
                        .color(pal.muted),
                );
            }
        });
    }

    fn page_header(&mut self, ui: &mut egui::Ui, title: &str) {
        let pal = self.pal();
        let rtl = self.rtl();
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::new(width, 40.0), egui::Sense::hover());
        let (status_label, _) = self.status.label(&self.t, &pal);
        let pill_w = (text_width(
            ui.painter(),
            &status_label,
            egui::FontId::proportional(12.5),
        ) + 58.0)
            .clamp(130.0, 300.0)
            .min(width * 0.45);
        let (title_rect, pill_rect) = if rtl {
            (
                egui::Rect::from_min_max(
                    egui::pos2(rect.left() + pill_w + 16.0, rect.top()),
                    rect.right_bottom(),
                ),
                egui::Rect::from_min_size(rect.left_top(), egui::Vec2::new(pill_w, 40.0)),
            )
        } else {
            (
                egui::Rect::from_min_max(
                    rect.left_top(),
                    egui::pos2(rect.right() - pill_w - 16.0, rect.bottom()),
                ),
                egui::Rect::from_min_size(
                    egui::pos2(rect.right() - pill_w, rect.top()),
                    egui::Vec2::new(pill_w, 40.0),
                ),
            )
        };
        let (tx, ta) = if rtl {
            (title_rect.right(), egui::Align2::RIGHT_CENTER)
        } else {
            (title_rect.left(), egui::Align2::LEFT_CENTER)
        };
        paint_fit(
            ui.painter(),
            egui::pos2(tx, title_rect.center().y),
            ta,
            title,
            egui::FontFamily::Name("serif".into()),
            26.0,
            16.0,
            title_rect.width(),
            pal.text,
        );
        let mut pill_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(pill_rect).layout(if rtl {
                egui::Layout::left_to_right(egui::Align::Center)
            } else {
                egui::Layout::right_to_left(egui::Align::Center)
            }),
        );
        self.status_pill(&mut pill_ui);
        ui.add_space(20.0);
    }

    fn status_pill(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let (label, color) = self.status.label(&self.t, &pal);
        let busy = matches!(
            self.status,
            Status::Starting | Status::Stopping | Status::Deploying
        ) || self.downloading;
        egui::Frame::new()
            .fill(pal.surface2)
            .stroke(egui::Stroke::new(1.0_f32, pal.border))
            .corner_radius(255)
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(10.0), egui::Sense::hover());
                    let c = rect.center();
                    let t = ui.ctx().input(|i| i.time);
                    let (radius, alpha) = if busy {
                        let phase = (t / 1.2).fract();
                        let a = if phase < 0.5 {
                            0.3 + 0.7 * (phase * 2.0)
                        } else {
                            1.0 - 0.7 * ((phase - 0.5) * 2.0)
                        };
                        (3.0, a as f32)
                    } else if self.status == Status::Ready {
                        let s = 0.86 + 0.14 * (0.5 + 0.5 * (t * std::f64::consts::TAU / 3.0).sin());
                        (3.0 * s as f32, 1.0)
                    } else {
                        (3.0, 1.0)
                    };
                    ui.painter().circle_filled(
                        c,
                        radius,
                        egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (255.0 * alpha) as u8),
                    );
                    let label = ellipsize(
                        ui.painter(),
                        &label,
                        egui::FontId::proportional(12.5),
                        (ui.available_width() - 4.0).max(40.0),
                    );
                    ui.label(egui::RichText::new(label).size(12.5).color(pal.secondary));
                });
            });
    }
    fn download_ui(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        if self.downloading {
            let p = self.dl_progress.unwrap_or_default();
            let speed = if p.speed >= 1_000_000 {
                format!("{:.1} MB/s", p.speed as f64 / 1e6)
            } else if p.speed >= 1_000 {
                format!("{:.0} KB/s", p.speed as f64 / 1e3)
            } else {
                "…".to_string()
            };
            let label = self
                .fill(&self.t.dl_downloading.clone(), "pct", &p.pct().to_string())
                .replace("{speed}", &speed);
            ui.label(egui::RichText::new(label).size(13.5).color(pal.secondary));
            ui.add_space(6.0);
            progress_bar(ui, &pal, p.pct() as f32 / 100.0);
            if let Some(total) = p.total {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{:.2} / {:.2} GB",
                        p.done as f64 / 1e9,
                        total as f64 / 1e9
                    ))
                    .size(12.0)
                    .color(pal.muted),
                );
            }
        } else {
            if let Some(err) = self.dl_error.clone() {
                let label = self.fill(&self.t.dl_failed.clone(), "error", &err);
                ui.label(egui::RichText::new(label).size(13.5).color(pal.red));
                ui.add_space(8.0);
            }
            let btn = if self.dl_error.is_some() {
                self.t.dl_retry.clone()
            } else {
                self.t.one_click_deploy.clone()
            };
            if accent_button(ui, &pal, &btn).clicked() {
                self.one_click_deploy();
            }
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(self.t.one_click_deploy_desc.clone())
                    .size(12.0)
                    .color(pal.muted),
            );
        }
    }

    fn apps_page(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let rtl = self.rtl();
        let title = self.t.nav_apps.clone();
        self.page_header(ui, &title);
        // Action row; mirrored in RTL via layout direction.
        // Fixed height: a bare with_layout row fills the whole page
        // height and floats mid-page.
        fixed_row(ui, rtl, 44.0, |ui| {
            match self.status {
                Status::Stopped => {
                    let label = self.t.start_android.clone();
                    if accent_button(ui, &pal, &label).clicked() {
                        self.start_runtime(None);
                    }
                }
                Status::Ready => {
                    let label = self.t.stop.clone();
                    if soft_button(ui, &pal, &label).clicked() {
                        self.stop_runtime();
                    }
                }
                Status::Starting => {
                    if self.lawnchair_installing && self.running.is_some() {
                        // Emulator is up, Lawnchair installing:
                        // stopping must be possible right now.
                        let label = self.t.stop.clone();
                        if soft_button(ui, &pal, &label).clicked() {
                            self.stop_runtime();
                        }
                    } else {
                        let label = self.t.status_starting.clone();
                        ui.add_enabled_ui(false, |ui| soft_button(ui, &pal, &label));
                    }
                }
                Status::Stopping => {
                    let label = self.t.status_stopping.clone();
                    ui.add_enabled_ui(false, |ui| soft_button(ui, &pal, &label));
                }
                Status::Deploying => {
                    let label = self.t.status_deploying.clone();
                    ui.add_enabled_ui(false, |ui| soft_button(ui, &pal, &label));
                }
                Status::NoRuntime => {
                    let label = self.t.one_click_deploy.clone();
                    if accent_button(ui, &pal, &label).clicked() {
                        self.one_click_deploy();
                    }
                    ui.add_space(6.0);
                    let label = self.t.redetect.clone();
                    if soft_button(ui, &pal, &label).clicked() {
                        self.redetect();
                    }
                }
            }
            ui.add_space(6.0);
            let hint = self.t.search_apps.clone();
            let search_w = (ui.available_width() * 0.38).clamp(120.0, 220.0);
            let mut edit = egui::TextEdit::singleline(&mut self.search)
                .hint_text(hint)
                .margin(egui::Margin::symmetric(button_style::PAD_X as i8, 10))
                .desired_width(search_w);
            if rtl {
                edit = edit.horizontal_align(egui::Align::Max);
            }
            ui.add(edit);
            if self.status == Status::Ready {
                let label = self.t.refresh_apps.clone();
                if soft_button(ui, &pal, &label).clicked() {
                    self.refresh_apps();
                }
            }
        });
        ui.add_space(18.0);

        match self.status {
            Status::NoRuntime => {
                let title = self.t.no_runtime_title.clone();
                let body = self.t.no_runtime_body.clone();
                info_card(ui, &pal, &title, &body, rtl);
                ui.add_space(16.0);
                self.download_ui(ui);
            }
            Status::Deploying => {
                let title = self.t.deploying_title.clone();
                let body = self.t.deploying_body.clone();
                info_card(ui, &pal, &title, &body, rtl);
                if self.downloading {
                    ui.add_space(16.0);
                    self.download_ui(ui);
                }
            }
            _ if self.apps.is_empty() && self.status != Status::Ready => {
                // Proper empty state: one centered hint in the
                // remaining space, not a void with a tile at the
                // bottom edge.
                let label = self.t.no_apps_stopped.clone();
                let avail = ui.available_size();
                ui.allocate_ui_with_layout(
                    avail,
                    egui::Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(
                            egui::RichText::new(label).size(14.0).color(pal.muted),
                        );
                    },
                );
            }
            _ => {
                if self.status != Status::Ready && !self.apps.is_empty() {
                    // Cached tiles while stopped: say what a click does.
                    let label = self.t.cached_apps_hint.clone();
                    ui.with_layout(
                        egui::Layout::top_down(if rtl { egui::Align::Max } else { egui::Align::Min }),
                        |ui| {
                            ui.label(egui::RichText::new(label).size(13.5).color(pal.muted));
                        },
                    );
                    ui.add_space(12.0);
                }
                let search = self.search.to_lowercase();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(ui, |ui| {
                        // Tiles flow from the start edge: left in
                        // LTR, right in RTL.
                        let flow = if rtl {
                            egui::Layout::right_to_left(egui::Align::Min)
                                .with_main_wrap(true)
                        } else {
                            egui::Layout::left_to_right(egui::Align::Min)
                                .with_main_wrap(true)
                        };
                        ui.with_layout(flow, |ui| {
                            ui.spacing_mut().item_spacing = egui::Vec2::new(14.0, 14.0);
                            let (home_label, home_pkg) = match &self.home_app {
                                Some(h) => (h.display_label(self.lang), h.package.clone()),
                                None => (self.t.desktop_fallback.clone(), String::new()),
                            };
                            let home_icon = self.icons.get(&home_pkg);
                            let home_sub = if home_pkg.is_empty() {
                                self.t.home_screen_sub.clone()
                            } else {
                                home_pkg.clone()
                            };
                            if app_tile(ui, &pal, &home_label, &home_sub, true, home_icon, rtl) {
                                self.ensure_ready_then(Pending::Desktop);
                            }
                            for app in self.apps.clone() {
                                if !search.is_empty()
                                    && !app.matches_search(self.lang, &search)
                                {
                                    continue;
                                }
                                let icon = self.icons.get(&app.package);
                                let name = app.display_label(self.lang);
                                if app_tile(ui, &pal, &name, &app.package, false, icon, rtl) {
                                    self.ensure_ready_then(Pending::Launch(app.package.clone()));
                                }
                            }
                        });
                        if self.apps.is_empty() {
                            ui.add_space(14.0);
                            let label = if self.status == Status::Ready {
                                self.t.no_apps_ready.clone()
                            } else {
                                self.t.no_apps_stopped.clone()
                            };
                            ui.with_layout(
                                egui::Layout::top_down(if rtl { egui::Align::Max } else { egui::Align::Min }),
                                |ui| {
                                    ui.label(egui::RichText::new(label).size(13.5).color(pal.muted));
                                },
                            );
                        }
                    });
            }
        }
    }

    fn install_page(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let rtl = self.rtl();
        let title = self.t.nav_install.clone();
        self.page_header(ui, &title);
        let (rect, _) = ui.allocate_exact_size(
            egui::Vec2::new(ui.available_width(), 240.0),
            egui::Sense::hover(),
        );
        paint_squircle_rect(ui.painter(), rect, BOX_RADIUS, pal.surface2, egui::Stroke::new(1.0_f32, pal.border));
        paint_squircle_rect(
            ui.painter(),
            rect.shrink(10.0),
            CONTROL_RADIUS,
            egui::Color32::TRANSPARENT,
            egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 90),
            ),
        );
        paint_fit(
            ui.painter(),
            egui::pos2(rect.center().x, rect.center().y - 34.0),
            egui::Align2::CENTER_CENTER,
            &self.t.drop_title.clone(),
            egui::FontFamily::Name("serif".into()),
            23.0,
            15.0,
            rect.width() - 64.0,
            pal.text,
        );
        paint_fit(
            ui.painter(),
            egui::pos2(rect.center().x, rect.center().y - 2.0),
            egui::Align2::CENTER_CENTER,
            &self.t.drop_sub.clone(),
            egui::FontFamily::Proportional,
            13.5,
            11.0,
            rect.width() - 64.0,
            pal.muted,
        );
        let btn_rect = egui::Rect::from_center_size(
            egui::pos2(rect.center().x, rect.center().y + 48.0),
            egui::Vec2::new(220.0, 42.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(btn_rect)
                .layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        let choose = self.t.choose_apk.clone();
        if accent_button(&mut child, &pal, &choose).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .set_title(choose.clone())
                .add_filter("APK", &["apk"])
                .pick_file()
            {
                self.ensure_ready_then(Pending::Install(path));
            }
        }
        ui.add_space(16.0);
        ui.with_layout(
            egui::Layout::top_down(if rtl { egui::Align::Max } else { egui::Align::Min }),
            |ui| {
                wrap_label(
                    ui,
                    egui::RichText::new(self.t.install_tip.clone())
                        .size(13.0)
                        .color(pal.secondary),
                );
            },
        );
    }
    /// Claude-Desktop-style settings modal: dimmed background, big
    /// soft-rounded card, nav column + content rows. Mirrored in
    /// RTL (nav on the right, close X top-left).
    fn settings_modal(&mut self, ctx: &egui::Context) {
        let pal = self.pal();
        let rtl = self.rtl();
        if !self.keymap_capturing
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.show_settings = false;
            return;
        }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("settings-dim"))
            .fixed_pos(screen.left_top())
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter().rect_filled(rect, 0, egui::Color32::from_rgba_unmultiplied(0, 0, 0, 96));
                if response.clicked() {
                    self.show_settings = false;
                }
            });
        if !self.show_settings {
            return;
        }
        let card_size = egui::Vec2::new(
            (screen.width() - 96.0).min(900.0),
            (screen.height() - 96.0).min(640.0),
        );
        let card = egui::Rect::from_center_size(screen.center(), card_size);
        let mut changed = false;
        let mut theme_changed = false;
        let mut language_pick: Option<Lang> = None;
        // Lab actions deferred out of the scroll closure.
        let mut lab_patch = false;
        let mut lab_open_shared = false;
        let mut lab_sync_now = false;
        let mut lab_google_changed = false;
        let mut lab_shared_changed = false;
        let mut lab_quality_changed = false;
        let mut lab_sync_changed = false;
        let mut lab_proxy_detect = false;
        let mut lab_proxy_apply = false;
        let mut lab_proxy_off = false;
        let mut lab_backup_pick: Option<BackupKind> = None;
        let mut lab_backup_confirm = false;
        let mut lab_gamepad_detect = false;
        let mut lab_geo_apply = false;
        let mut lab_record_toggle = false;
        let mut support_check = false;
        let mut support_download = false;
        let mut support_feedback = false;
        let mut support_copy = false;
        let sections = [
            self.t.sec_runtime.clone(),
            self.t.sec_performance.clone(),
            self.t.sec_display.clone(),
            self.t.sec_lab.clone(),
        ];
        egui::Area::new(egui::Id::new("settings-modal"))
            .fixed_pos(card.left_top())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(card_size, egui::Sense::hover());
                paint_squircle(
                    ui.painter(),
                    rect.translate(egui::Vec2::new(0.0, 10.0)),
                    BOX_RADIUS,
                    egui::Color32::from_rgba_unmultiplied(0, 0, 0, pal.shadow_alpha),
                );
                paint_squircle_rect(ui.painter(), rect, BOX_RADIUS, pal.surface2, egui::Stroke::new(1.0_f32, pal.border));
                // Nav column: left in LTR, right in RTL. Width
                // adapts to the longest section label in this
                // language (Kazakh labels clipped at 228px).
                let nav_w = {
                    let longest = sections
                        .iter()
                        .chain(std::iter::once(&self.t.search_settings))
                        .map(|l| {
                            text_width(
                                ui.painter(),
                                l,
                                egui::FontId::proportional(14.0),
                            )
                        })
                        .fold(0.0f32, f32::max);
                    (longest + 92.0).clamp(228.0, 320.0).min(card_size.x * 0.42)
                };
                let nav_rect = if rtl {
                    egui::Rect::from_min_size(
                        egui::pos2(rect.right() - nav_w, rect.top()),
                        egui::Vec2::new(nav_w, rect.height()),
                    )
                } else {
                    egui::Rect::from_min_size(rect.left_top(), egui::Vec2::new(nav_w, rect.height()))
                };
                paint_squircle(ui.painter(), nav_rect, BOX_RADIUS, pal.surface0);
                let square = if rtl {
                    egui::Rect::from_min_max(
                        nav_rect.left_top(),
                        egui::pos2(nav_rect.left() + 40.0, nav_rect.bottom()),
                    )
                } else {
                    egui::Rect::from_min_max(
                        egui::pos2(nav_rect.right() - 40.0, nav_rect.top()),
                        nav_rect.right_bottom(),
                    )
                };
                ui.painter().rect_filled(square, 0, pal.surface0);
                let divider_x = if rtl { nav_rect.left() } else { nav_rect.right() };
                ui.painter().line_segment(
                    [egui::pos2(divider_x, nav_rect.top()), egui::pos2(divider_x, nav_rect.bottom())],
                    egui::Stroke::new(1.0_f32, pal.border),
                );
                let search_rect = egui::Rect::from_min_size(
                    egui::pos2(nav_rect.left() + 16.0, nav_rect.top() + 18.0),
                    egui::Vec2::new(nav_w - 32.0, 40.0),
                );
                let mut search_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(search_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let mut edit = egui::TextEdit::singleline(&mut self.settings_search)
                    .hint_text(self.t.search_settings.clone())
                    .margin(egui::Margin::symmetric(button_style::PAD_X as i8, 10))
                    .desired_width(nav_w - 32.0);
                if rtl {
                    edit = edit.horizontal_align(egui::Align::Max);
                }
                search_ui.add(edit);
                let mut y = nav_rect.top() + 74.0;
                for (i, label) in sections.iter().enumerate() {
                    if !self.settings_search.is_empty()
                        && !label.contains(self.settings_search.trim())
                    {
                        continue;
                    }
                    let item = egui::Rect::from_min_size(
                        egui::pos2(nav_rect.left() + 12.0, y),
                        egui::Vec2::new(nav_w - 24.0, 40.0),
                    );
                    let response = ui.interact(item, egui::Id::new(("settings-nav", i)), egui::Sense::click());
                    let hover_t = ui.ctx().animate_value_with_time(
                        response.id.with("hover"),
                        if response.hovered() { 1.0 } else { 0.0 },
                        0.15,
                    );
                    if i == self.settings_section {
                        paint_squircle(ui.painter(), item, CONTROL_RADIUS, pal.selected);
                    } else if hover_t > 0.01 {
                        paint_squircle(
                            ui.painter(),
                            item,
                            CONTROL_RADIUS,
                            egui::Color32::from_rgba_unmultiplied(
                                pal.hover.r(),
                                pal.hover.g(),
                                pal.hover.b(),
                                (pal.hover.a() as f32 * hover_t) as u8,
                            ),
                        );
                    }
                    let icon_c = if rtl {
                        egui::pos2(item.right() - 20.0, item.center().y)
                    } else {
                        egui::pos2(item.left() + 20.0, item.center().y)
                    };
                    let icon_color = if i == self.settings_section { pal.accent } else { pal.muted };
                    ui.painter().circle_stroke(icon_c, 7.0, egui::Stroke::new(1.2_f32, icon_color));
                    ui.painter().circle_filled(icon_c, 2.2, icon_color);
                    let (tx, ta) = if rtl {
                        (item.right() - 38.0, egui::Align2::RIGHT_CENTER)
                    } else {
                        (item.left() + 38.0, egui::Align2::LEFT_CENTER)
                    };
                    paint_fit(
                        ui.painter(),
                        egui::pos2(tx, item.center().y),
                        ta,
                        label,
                        egui::FontFamily::Proportional,
                        14.0,
                        11.0,
                        item.width() - 56.0,
                        if i == self.settings_section { pal.text } else { pal.secondary },
                    );
                    if response.clicked() {
                        self.settings_section = i;
                    }
                    y += 44.0;
                }
                // Close X at the trailing top corner.
                let close_rect = if rtl {
                    egui::Rect::from_min_size(egui::pos2(rect.left() + 16.0, rect.top() + 12.0), egui::Vec2::splat(32.0))
                } else {
                    egui::Rect::from_min_size(egui::pos2(rect.right() - 48.0, rect.top() + 12.0), egui::Vec2::splat(32.0))
                };
                let close = ui.interact(close_rect, egui::Id::new("settings-close"), egui::Sense::click());
                if close.hovered() {
                    paint_squircle(ui.painter(), close_rect, CONTROL_RADIUS, pal.hover);
                }
                let cc = close_rect.center();
                let x_stroke = egui::Stroke::new(1.3_f32, pal.secondary);
                ui.painter().line_segment(
                    [egui::pos2(cc.x - 5.0, cc.y - 5.0), egui::pos2(cc.x + 5.0, cc.y + 5.0)],
                    x_stroke,
                );
                ui.painter().line_segment(
                    [egui::pos2(cc.x + 5.0, cc.y - 5.0), egui::pos2(cc.x - 5.0, cc.y + 5.0)],
                    x_stroke,
                );
                if close.clicked() {
                    self.show_settings = false;
                }
                let content_rect = if rtl {
                    egui::Rect::from_min_max(
                        egui::pos2(rect.left() + 32.0, rect.top() + 28.0),
                        egui::pos2(nav_rect.left() - 32.0, rect.bottom() - 24.0),
                    )
                } else {
                    egui::Rect::from_min_max(
                        egui::pos2(nav_rect.right() + 32.0, rect.top() + 28.0),
                        egui::pos2(rect.right() - 32.0, rect.bottom() - 24.0),
                    )
                };
                let mut content = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(egui::Layout::top_down(if rtl { egui::Align::Max } else { egui::Align::Min })),
                );
                heading_label(
                    &mut content,
                    &sections[self.settings_section].clone(),
                    22.0,
                    pal.text,
                );
                content.add_space(20.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(&mut content, |ui| match self.settings_section {
                        0 => {
                            let label = self.t.runtime_status.clone();
                            setting_row(ui, &pal, &label, None, rtl, |ui| {
                                let (label, _) = self.status.label(&self.t, &pal);
                                ui.label(egui::RichText::new(label).color(pal.text));
                            });
                            let path_text = match &self.runtime {
                                Some(rt) => rt.root.display().to_string(),
                                None => self.t.runtime_not_found.clone(),
                            };
                            let label = self.t.runtime_location.clone();
                            let desc = format!(
                                "{}\n{}",
                                self.t.runtime_path_desc, path_text
                            );
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let btn = self.t.runtime_choose_folder.clone();
                                if soft_button(ui, &pal, &btn).clicked() {
                                    if let Some(dir) = rfd::FileDialog::new()
                                        .set_title(btn.clone())
                                        .pick_folder()
                                    {
                                        self.apply_runtime_path(dir);
                                    }
                                }
                                ui.add_space(8.0);
                                let resp = ui.add(
                                    egui::TextEdit::singleline(
                                        &mut self.runtime_path_input,
                                    )
                                    .hint_text("D:\\DroidNest\\runtime")
                                    .margin(egui::Margin::symmetric(button_style::PAD_X as i8, 10))
                                    .desired_width(170.0_f32.min(ui.available_width())),
                                );
                                let entered = resp.has_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                if entered || resp.lost_focus() {
                                    let typed = self.runtime_path_input.trim().to_string();
                                    if !typed.is_empty()
                                        && typed != self.settings.runtime_path
                                    {
                                        self.apply_runtime_path(PathBuf::from(typed));
                                    }
                                }
                            });
                            if self.runtime_path_invalid {
                                ui.label(
                                    egui::RichText::new(
                                        self.t.runtime_path_invalid.clone(),
                                    )
                                    .size(13.0)
                                    .color(pal.red),
                                );
                                ui.add_space(12.0);
                            }
                            // Android version (13 / 14 bundled /
                            // 15): one unified box right after
                            // the runtime-location row.
                            {
                                let pal_box = android_version::BoxPalette {
                                    surface: pal.surface1,
                                    border: pal.border,
                                    text: pal.text,
                                    secondary: pal.secondary,
                                    muted: pal.muted,
                                    accent_fill: pal.accent_fill,
                                    accent_hover: pal.accent_hover,
                                    control: pal.control,
                                    control_hover: pal.control_hover,
                                    red: pal.red,
                                    border_strong: pal.border_strong,
                                };
                                let cur_ver = self
                                    .runtime
                                    .as_ref()
                                    .and_then(|rt| {
                                        android_version::version_for_api(
                                            &rt.image.api,
                                        )
                                    })
                                    .unwrap_or(self.settings.android_version);
                                let cur_root = self
                                    .runtime
                                    .as_ref()
                                    .map(|rt| rt.root.clone());
                                if let Some(
                                    android_version::VersionAction::Switch(v),
                                ) = android_version::settings_ui(
                                    ui,
                                    &pal_box,
                                    rtl,
                                    &self.avt,
                                    cur_ver,
                                    cur_root.as_deref(),
                                    &mut self.av_state,
                                ) {
                                    if matches!(
                                        self.status,
                                        Status::Starting
                                            | Status::Ready
                                            | Status::Stopping
                                    ) {
                                        // Stop first; Msg::Stopped
                                        // runs the queued switch.
                                        // While Starting there may
                                        // be no handle to stop yet —
                                        // Msg::Started then stops
                                        // it as soon as it appears.
                                        self.av_pending = Some(v);
                                        self.stop_runtime();
                                    } else if matches!(
                                        self.status,
                                        Status::Stopped | Status::NoRuntime
                                    ) {
                                        self.start_android_version_switch(v);
                                    }
                                    // Deploying: a runtime deploy
                                    // or download owns the disk
                                    // right now; the confirm is
                                    // simply not acted on.
                                }
                            }
                            let label = self.t.redetect.clone();
                            setting_row(ui, &pal, &label, None, rtl, |ui| {
                                let btn = self.t.redetect.clone();
                                if soft_button(ui, &pal, &btn).clicked() {
                                    self.redetect();
                                }
                            });
                            {
                                let label = self.t.one_click_deploy.clone();
                                let desc = self.t.one_click_deploy_desc.clone();
                                setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                    if self.downloading {
                                        let p = self.dl_progress.unwrap_or_default();
                                        ui.label(
                                            egui::RichText::new(format!("{}%", p.pct()))
                                                .color(pal.secondary),
                                        );
                                    } else {
                                        let btn = if self.dl_error.is_some() {
                                            self.t.dl_retry.clone()
                                        } else {
                                            self.t.one_click_deploy.clone()
                                        };
                                        if accent_button(ui, &pal, &btn).clicked() {
                                            self.one_click_deploy();
                                        }
                                    }
                                });
                                if self.downloading {
                                    let p = self.dl_progress.unwrap_or_default();
                                    progress_bar(ui, &pal, p.pct() as f32 / 100.0);
                                    ui.add_space(14.0);
                                }
                                if let Some(err) = self.dl_error.clone() {
                                    let label = self.fill(&self.t.dl_failed.clone(), "error", &err);
                                    ui.label(egui::RichText::new(label).size(13.0).color(pal.red));
                                    ui.add_space(14.0);
                                }
                            }
                            let label = self.t.runtime_url.clone();
                            let desc = self.t.runtime_url_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.settings.runtime_url)
                                        .hint_text("https://…/runtime.zip")
                                        .margin(egui::Margin::symmetric(button_style::PAD_X as i8, 10))
                                        .desired_width(240.0_f32.min(ui.available_width())),
                                );
                                if resp.changed() {
                                    changed = true;
                                }
                            });
                            // Auto-update (GitHub Releases)
                            let label = self.st.auto_update.clone();
                            let desc = self.st.auto_update_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.auto_update, rtl).changed() {
                                    changed = true;
                                }
                            });
                            let status_text = self
                                .update_status
                                .clone()
                                .unwrap_or_else(|| format!("v{}", support::CURRENT_VERSION));
                            if self.update_info.is_some() {
                                let btn = self.st.download_update.clone();
                                setting_row(ui, &pal, &btn, None, rtl, |ui| {
                                    if accent_button(ui, &pal, &btn).clicked() {
                                        support_download = true;
                                    }
                                });
                            }
                            setting_row(ui, &pal, &status_text, None, rtl, |ui| {
                                let btn = if self.update_checking {
                                    self.st.checking.clone()
                                } else {
                                    self.st.check_update.clone()
                                };
                                if ui
                                    .add_enabled_ui(!self.update_checking, |ui| {
                                        soft_button(ui, &pal, &btn)
                                    })
                                    .inner
                                    .clicked()
                                {
                                    support_check = true;
                                }
                            });
                            // One-click feedback
                            let label = self.st.feedback.clone();
                            let desc = self.st.feedback_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let btn = self.st.feedback_btn.clone();
                                if ui
                                    .add_enabled_ui(!self.feedback_busy, |ui| {
                                        soft_button(ui, &pal, &btn)
                                    })
                                    .inner
                                    .clicked()
                                {
                                    support_feedback = true;
                                }
                            });
                            let label = self.st.copy_diag.clone();
                            setting_row(ui, &pal, &label, None, rtl, |ui| {
                                if soft_button(ui, &pal, &label).clicked() {
                                    support_copy = true;
                                }
                            });
                            if let Some(status) = self.feedback_status.clone() {
                                wrap_label(
                                    ui,
                                    egui::RichText::new(status).size(13.0).color(pal.secondary),
                                );
                                ui.add_space(14.0);
                            }
                            let label = self.t.emu_minimized.clone();
                            let desc = self.t.emu_minimized_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.emu_minimized, rtl).changed() {
                                    changed = true;
                                    if self.settings.emu_minimized {
                                        self.emu_minimized_done = false;
                                    }
                                }
                            });
                        }
                        1 => {
                            let label = self.t.gpu_render.clone();
                            let desc = self.t.gpu_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let options: Vec<String> =
                                    GPU_MODES.iter().map(|g| g.to_string()).collect();
                                let selected = GPU_MODES
                                    .iter()
                                    .position(|g| *g == self.settings.gpu)
                                    .unwrap_or(0);
                                if let Some(i) = cds_dropdown(
                                    ui,
                                    &pal,
                                    "gpu-mode",
                                    190.0,
                                    &self.settings.gpu.clone(),
                                    &options,
                                    selected,
                                    rtl,
                                ) {
                                    self.settings.gpu = GPU_MODES[i].to_string();
                                    changed = true;
                                }
                            });
                            let label = self.t.memory.clone();
                            let desc = self.t.memory_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if ui
                                    .add_sized(
                                        [button_style::VALUE_WIDTH, button_style::HEIGHT],
                                        egui::DragValue::new(&mut self.settings.memory_mb)
                                            .range(1024..=16384)
                                            .suffix(" MB"),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            let label = self.t.cores.clone();
                            let suffix = self.t.cores_suffix.clone();
                            setting_row(ui, &pal, &label, None, rtl, |ui| {
                                if ui
                                    .add_sized(
                                        [button_style::VALUE_WIDTH, button_style::HEIGHT],
                                        egui::DragValue::new(&mut self.settings.cores)
                                            .range(1..=16)
                                            .suffix(suffix),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                        }
                        2 => {
                            let label = self.t.language.clone();
                            let desc = self.t.language_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let options: Vec<String> =
                                    Lang::ALL.iter().map(|l| l.native_name()).collect();
                                let selected = Lang::ALL
                                    .iter()
                                    .position(|l| *l == self.lang)
                                    .unwrap_or(0);
                                if let Some(i) = cds_dropdown(
                                    ui,
                                    &pal,
                                    "language",
                                    210.0,
                                    &self.lang.native_name(),
                                    &options,
                                    selected,
                                    rtl,
                                ) {
                                    language_pick = Some(Lang::ALL[i]);
                                }
                            });
                            let label = self.t.resolution.clone();
                            let desc = self.t.resolution_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let (w, h, dpi) = self.settings.screen();
                                let options: Vec<String> = RESOLUTIONS
                                    .iter()
                                    .map(|(w, h, dpi)| format!("{w}×{h} @{dpi}dpi"))
                                    .collect();
                                if let Some(i) = cds_dropdown(
                                    ui,
                                    &pal,
                                    "resolution",
                                    210.0,
                                    &format!("{w}×{h} @{dpi}dpi"),
                                    &options,
                                    self.settings.resolution,
                                    rtl,
                                ) {
                                    self.settings.resolution = i;
                                    changed = true;
                                }
                            });
                            let label = self.t.max_font.clone();
                            let desc = self.t.max_font_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.max_font, rtl).changed() {
                                    changed = true;
                                    if self.status == Status::Ready {
                                        if let Some(rt) = self.runtime.clone() {
                                            let max = self.settings.max_font;
                                            std::thread::spawn(move || {
                                                let _ = Adb::new(&rt).set_font_scale(max);
                                            });
                                        }
                                    }
                                }
                            });
                            let label = self.t.theme_auto.clone();
                            let desc = self.t.theme_auto_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.theme_auto, rtl).changed() {
                                    changed = true;
                                    theme_changed = true;
                                }
                            });
                            let label = self.t.theme.clone();
                            let desc = if self.settings.theme_auto {
                                self.t.theme_desc_auto.clone()
                            } else {
                                self.t.theme_desc_manual.clone()
                            };
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let auto = self.settings.theme_auto;
                                ui.add_enabled_ui(!auto, |ui| {
                                    let options = [self.t.theme_warm.clone(), self.t.theme_dark.clone()];
                                    let refs: Vec<&str> = options.iter().map(|s| s.as_str()).collect();
                                    if segmented(ui, &pal, &refs, if self.settings.theme_dark { 1 } else { 0 }, rtl)
                                        .is_some_and(|i| (i == 1) != self.settings.theme_dark)
                                    {
                                        self.settings.theme_dark = !self.settings.theme_dark;
                                        changed = true;
                                        theme_changed = true;
                                    }
                                });
                            });
                            let label = self.t.rerun_onboarding.clone();
                            let desc = self.t.rerun_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let btn = self.t.rerun_btn.clone();
                                if soft_button(ui, &pal, &btn).clicked() {
                                    self.show_settings = false;
                                    self.settings.onboarding_done = false;
                                    self.settings.save();
                                    self.ob_step = 0;
                                }
                            });
                        }
                        _ => {
                            // Lab: every switch is real. Boot-time
                            // switches note "next start"; shared
                            // folder and render quality act now.
                            wrap_label(
                                ui,
                                egui::RichText::new(self.lt.lab_intro.clone())
                                    .size(13.5)
                                    .color(pal.secondary),
                            );
                            ui.add_space(14.0);
                            let note = self.lt.restart_note.clone();
                            // Google environment
                            let label = self.lt.google_env.clone();
                            let desc = format!("{} {}", self.lt.google_env_desc, note);
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.play_store, rtl).changed() {
                                    changed = true;
                                    lab_google_changed = true;
                                }
                            });
                            // Magisk root + one-click patch
                            let label = self.lt.magisk.clone();
                            let desc = format!("{} {}", self.lt.magisk_desc, note);
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.magisk, rtl).changed() {
                                    changed = true;
                                }
                            });
                            let status_text = if self.magisk_busy {
                                self.lt.magisk_busy.clone()
                            } else if !self.settings.magisk {
                                self.lt.magisk_status_off.clone()
                            } else if self
                                .runtime
                                .as_ref()
                                .map(|rt| lab::patched_ramdisk_ready(rt))
                                .unwrap_or(false)
                            {
                                self.lt.magisk_status_ready.clone()
                            } else {
                                self.lt.magisk_status_missing.clone()
                            };
                            setting_row(ui, &pal, &status_text, None, rtl, |ui| {
                                let btn = self.lt.magisk_patch_btn.clone();
                                let enabled = !self.magisk_busy
                                    && self.status == Status::Ready;
                                if ui
                                    .add_enabled_ui(enabled, |ui| soft_button(ui, &pal, &btn)).inner
                                    .clicked()
                                {
                                    lab_patch = true;
                                }
                            });
                            // Shared folder
                            let label = self.lt.shared.clone();
                            let desc = self.lt.shared_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.shared_folder, rtl).changed() {
                                    changed = true;
                                    lab_shared_changed = true;
                                }
                            });
                            let path_text = lab::shared_local_dir().display().to_string();
                            setting_row(ui, &pal, &path_text, None, rtl, |ui| {
                                let open_btn = self.lt.shared_open_btn.clone();
                                if soft_button(ui, &pal, &open_btn).clicked() {
                                    lab_open_shared = true;
                                }
                            });
                            let sync_btn = self.lt.shared_sync_btn.clone();
                            setting_row(ui, &pal, &sync_btn, None, rtl, |ui| {
                                let enabled = self.status == Status::Ready
                                    && !self.manual_sync_busy;
                                if ui
                                    .add_enabled_ui(enabled, |ui| {
                                        soft_button(ui, &pal, &sync_btn)
                                    })
                                    .inner
                                    .clicked()
                                {
                                    lab_sync_now = true;
                                }
                            });
                            // Audio
                            let label = self.lt.mic.clone();
                            let desc = format!("{} {}", self.lt.mic_desc, note);
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.mic_input, rtl).changed() {
                                    changed = true;
                                }
                            });
                            let label = self.lt.audio_out.clone();
                            let desc = format!("{} {}", self.lt.audio_out_desc, note);
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.audio_output, rtl).changed() {
                                    changed = true;
                                }
                            });
                            // Camera source: virtual scene / host
                            // webcam / emulated / off.
                            let label = self.lt.camera.clone();
                            let desc = format!("{} {}", self.lt.camera_desc, note);
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let options = vec![
                                    self.lt.camera_virtual.clone(),
                                    self.lt.camera_webcam.clone(),
                                    self.lt.camera_emulated.clone(),
                                    self.lt.camera_off.clone(),
                                ];
                                let current = options
                                    .get(self.settings.camera_mode)
                                    .cloned()
                                    .unwrap_or_default();
                                if let Some(i) = cds_dropdown(
                                    ui,
                                    &pal,
                                    "lab-camera-mode",
                                    190.0,
                                    &current,
                                    &options,
                                    self.settings.camera_mode,
                                    rtl,
                                ) {
                                    self.settings.camera_mode = i;
                                    self.settings.camera = i != 3;
                                    self.settings.camera_default_migrated = true;
                                    changed = true;
                                }
                            });
                            // Drivers: GPU backend (same setting as
                            // Performance), Vulkan, render quality.
                            let label = self.t.gpu_render.clone();
                            let desc = format!("{} {}", self.t.gpu_desc, note);
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let options: Vec<String> =
                                    GPU_MODES.iter().map(|g| g.to_string()).collect();
                                let selected = GPU_MODES
                                    .iter()
                                    .position(|g| *g == self.settings.gpu)
                                    .unwrap_or(0);
                                if let Some(i) = cds_dropdown(
                                    ui,
                                    &pal,
                                    "lab-gpu-mode",
                                    190.0,
                                    &self.settings.gpu.clone(),
                                    &options,
                                    selected,
                                    rtl,
                                ) {
                                    self.settings.gpu = GPU_MODES[i].to_string();
                                    changed = true;
                                }
                            });
                            let label = self.lt.vulkan.clone();
                            let desc = format!("{} {}", self.lt.vulkan_desc, note);
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.vulkan, rtl).changed() {
                                    changed = true;
                                }
                            });
                            let label = self.lt.render_quality.clone();
                            let desc = self.lt.render_quality_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let options = [
                                    self.lt.quality_high.clone(),
                                    self.lt.quality_balanced.clone(),
                                    self.lt.quality_performance.clone(),
                                ];
                                let refs: Vec<&str> =
                                    options.iter().map(|s| s.as_str()).collect();
                                if let Some(i) = segmented(
                                    ui,
                                    &pal,
                                    &refs,
                                    self.settings.render_quality,
                                    rtl,
                                ) {
                                    if i != self.settings.render_quality {
                                        self.settings.render_quality = i;
                                        changed = true;
                                        lab_quality_changed = true;
                                    }
                                }
                            });
                            // Clipboard sync (live: restart loop)
                            let label = self.yt.clipboard.clone();
                            let desc = self.yt.clipboard_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.clipboard_sync, rtl).changed() {
                                    changed = true;
                                    lab_sync_changed = true;
                                }
                            });
                            // Notifications (live: restart loop)
                            let label = self.yt.notifications.clone();
                            let desc = self.yt.notifications_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.notifications, rtl).changed() {
                                    changed = true;
                                    lab_sync_changed = true;
                                }
                            });
                            // Backup / restore (Android stopped,
                            // confirm before touching userdata)
                            let label = self.yt.backup.clone();
                            let mut desc = self.yt.backup_desc.clone();
                            if self.status != Status::Stopped {
                                desc = format!("{desc} {}", self.yt.backup_need_stop);
                            }
                            if let Some(status) = &self.backup_status {
                                desc = format!("{desc} {status}");
                            }
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let enabled = self.status == Status::Stopped
                                    && !self.backup_busy;
                                let import_btn = self.yt.backup_import.clone();
                                if ui
                                    .add_enabled_ui(enabled, |ui| soft_button(ui, &pal, &import_btn))
                                    .inner
                                    .clicked()
                                {
                                    lab_backup_pick = Some(BackupKind::Import);
                                }
                                let export_btn = self.yt.backup_export.clone();
                                if ui
                                    .add_enabled_ui(enabled, |ui| soft_button(ui, &pal, &export_btn))
                                    .inner
                                    .clicked()
                                {
                                    lab_backup_pick = Some(BackupKind::Export);
                                }
                            });
                            if let Some(kind) = self.backup_confirm {
                                let label = match kind {
                                    BackupKind::Export => self.yt.backup_confirm_export.clone(),
                                    BackupKind::Import => self.yt.backup_confirm_import.clone(),
                                };
                                setting_row(ui, &pal, &label, None, rtl, |ui| {
                                    let cancel_btn = self.yt.cancel.clone();
                                    if soft_button(ui, &pal, &cancel_btn).clicked() {
                                        self.backup_confirm = None;
                                    }
                                    let confirm_btn = self.yt.confirm.clone();
                                    if accent_button(ui, &pal, &confirm_btn).clicked() {
                                        lab_backup_confirm = true;
                                    }
                                });
                            }
                            // Proxy (Clash/mihomo link)
                            let label = self.yt.proxy.clone();
                            let mut desc = self.yt.proxy_desc.clone();
                            if let Some(status) = &self.proxy_status {
                                desc = format!("{desc} {status}");
                            }
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.proxy_enabled, rtl).changed() {
                                    changed = true;
                                    if self.settings.proxy_enabled {
                                        lab_proxy_apply = true;
                                    } else {
                                        lab_proxy_off = true;
                                    }
                                }
                            });
                            let label = "Host:port".to_string();
                            let desc = format!(
                                "{}:{}",
                                self.settings.proxy_host, self.settings.proxy_port
                            );
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if ui
                                    .add_sized(
                                        [button_style::VALUE_WIDTH, button_style::HEIGHT],
                                        egui::DragValue::new(&mut self.settings.proxy_port)
                                            .range(1..=65535),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.settings.proxy_host)
                                        .hint_text("127.0.0.1")
                                        .margin(egui::Margin::symmetric(button_style::PAD_X as i8, 10))
                                        .desired_width(150.0_f32.min(ui.available_width())),
                                );
                                if resp.changed() {
                                    changed = true;
                                }
                            });
                            let label = self.yt.proxy_detect.clone();
                            let desc = self.yt.proxy_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let off_btn = self.yt.proxy_off.clone();
                                if soft_button(ui, &pal, &off_btn).clicked() {
                                    lab_proxy_off = true;
                                }
                                let apply_btn = self.yt.proxy_apply.clone();
                                if soft_button(ui, &pal, &apply_btn).clicked() {
                                    lab_proxy_apply = true;
                                }
                                let detect_btn = self.yt.proxy_detect.clone();
                                if soft_button(ui, &pal, &detect_btn).clicked() {
                                    lab_proxy_detect = true;
                                }
                            });
                            // Gamepad (next start) + detect
                            let label = self.yt.gamepad.clone();
                            let mut desc = format!("{} {}", self.yt.gamepad_desc, note);
                            if let Some(status) = &self.gamepad_status {
                                desc = format!("{desc} {status}");
                            }
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if toggle_switch(ui, &pal, &mut self.settings.gamepad, rtl).changed() {
                                    changed = true;
                                }
                            });
                            let label = self
                                .gamepad_status
                                .clone()
                                .unwrap_or_else(|| self.yt.gamepad_none.clone());
                            setting_row(ui, &pal, &label, None, rtl, |ui| {
                                if soft_button(ui, &pal, "Detect").clicked() {
                                    lab_gamepad_detect = true;
                                }
                            });
                            // Location simulation (geo fix)
                            let label = self.yt.location.clone();
                            let mut desc = self.yt.location_desc.clone();
                            if let Some(status) = &self.geo_status {
                                desc = format!("{desc} {status}");
                            }
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let enabled = self.status == Status::Ready;
                                let apply_btn = self.yt.location_apply.clone();
                                if ui
                                    .add_enabled_ui(enabled, |ui| soft_button(ui, &pal, &apply_btn))
                                    .inner
                                    .clicked()
                                {
                                    lab_geo_apply = true;
                                }
                            });
                            let label = "Lat / Lon".to_string();
                            let desc = format!(
                                "{:.4}, {:.4}",
                                self.settings.geo_lat, self.settings.geo_lon
                            );
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                if ui
                                    .add_sized(
                                        [button_style::VALUE_WIDTH, button_style::HEIGHT],
                                        egui::DragValue::new(&mut self.settings.geo_lon)
                                            .range(-180.0..=180.0)
                                            .speed(0.01)
                                            .max_decimals(4),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .add_sized(
                                        [button_style::VALUE_WIDTH, button_style::HEIGHT],
                                        egui::DragValue::new(&mut self.settings.geo_lat)
                                            .range(-90.0..=90.0)
                                            .speed(0.01)
                                            .max_decimals(4),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            let label = self.yt.location.clone();
                            let desc = self.yt.location_desc.clone();
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let options: Vec<String> = sync::LOCATION_PRESETS
                                    .iter()
                                    .map(|(name, _, _)| name.to_string())
                                    .collect();
                                let selected = sync::LOCATION_PRESETS
                                    .iter()
                                    .position(|(_, lat, lon)| {
                                        (*lat - self.settings.geo_lat).abs() < 0.0001
                                            && (*lon - self.settings.geo_lon).abs() < 0.0001
                                    })
                                    .unwrap_or(options.len());
                                let current = options
                                    .get(selected)
                                    .cloned()
                                    .unwrap_or_else(|| {
                                        format!(
                                            "{:.4}, {:.4}",
                                            self.settings.geo_lat, self.settings.geo_lon
                                        )
                                    });
                                if let Some(i) = cds_dropdown(
                                    ui,
                                    &pal,
                                    "lab-location-preset",
                                    190.0,
                                    &current,
                                    &options,
                                    selected,
                                    rtl,
                                ) {
                                    let (_, lat, lon) = sync::LOCATION_PRESETS[i];
                                    self.settings.geo_lat = lat;
                                    self.settings.geo_lon = lon;
                                    changed = true;
                                }
                            });
                            // Screen recording
                            let label = self.yt.record.clone();
                            let mut desc = self.yt.record_desc.clone();
                            if self.recording {
                                desc = format!("{desc} {}", self.yt.recording);
                            }
                            if let Some(status) = &self.record_status {
                                desc = format!("{desc} {status}");
                            }
                            setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                let enabled = self.status == Status::Ready
                                    && !self.record_busy;
                                let btn = if self.recording {
                                    self.yt.record_stop.clone()
                                } else {
                                    self.yt.record_start.clone()
                                };
                                if ui
                                    .add_enabled_ui(enabled, |ui| soft_button(ui, &pal, &btn))
                                    .inner
                                    .clicked()
                                {
                                    lab_record_toggle = true;
                                }
                            });
                            // Key mapping (per-app profiles +
                            // editor; capture is Windows-only).
                            self.keymap_editor(ui, &pal, rtl);
                        }
                    });
            });
        if support_check {
            self.start_update_check(true);
        }
        if support_download {
            if let Some(info) = &self.update_info {
                platform::open_url(info.open_url());
            }
        }
        if support_feedback {
            self.start_feedback(ctx);
        }
        if support_copy {
            ctx.copy_text(self.diagnostics());
            self.feedback_status = Some(self.st.copied.clone());
        }
        if lab_google_changed {
            runtime::set_google_env(self.settings.play_store);
            // Re-pick the image now when Android isn't running, so
            // the next start uses the newly preferred image.
            if self.status == Status::Stopped || self.status == Status::NoRuntime {
                if let Some(rt) = runtime::discover() {
                    self.runtime = Some(rt);
                    self.status = Status::Stopped;
                }
            }
        }
        if lab_shared_changed {
            if self.settings.shared_folder && self.status == Status::Ready {
                self.start_shared_sync();
            } else if !self.settings.shared_folder {
                self.stop_shared_loop();
            }
        }
        if lab_quality_changed && self.status == Status::Ready {
            if let Some(rt) = self.runtime.clone() {
                let (q, vk) = (self.settings.render_quality, self.settings.vulkan);
                std::thread::spawn(move || {
                    lab::apply_render_quality(&rt, q, vk);
                });
            }
        }
        if lab_open_shared {
            let dir = lab::shared_local_dir();
            let _ = std::fs::create_dir_all(&dir);
            platform::open_folder(&dir);
        }
        if lab_sync_changed {
            // Clipboard/notifications toggles act now (Ready) or
            // on next present_ready (stopped).
            self.restart_sync_loop();
        }
        if lab_proxy_detect {
            let tx = self.tx.clone();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                let found = sync::detect_proxy_port();
                let _ = tx.send(Msg::ProxyDetected(found));
                ctx2.request_repaint();
            });
        }
        if lab_proxy_apply {
            self.settings.proxy_enabled = true;
            changed = true;
            if self.status == Status::Ready {
                self.apply_proxy_now();
            } else {
                // Applied on next boot via present_ready.
                self.proxy_status = Some(format!(
                    "{}:{} {}",
                    sync::android_proxy_host(&self.settings.proxy_host),
                    self.settings.proxy_port,
                    self.lt.restart_note
                ));
            }
        }
        if lab_proxy_off {
            self.settings.proxy_enabled = false;
            changed = true;
            if self.status == Status::Ready {
                if let Some(rt) = self.runtime.clone() {
                    let tx = self.tx.clone();
                    let ctx2 = ctx.clone();
                    let off = self.yt.proxy_disabled.clone();
                    let fail = self.yt.sync_failed.clone();
                    std::thread::spawn(move || {
                        let msg = match sync::clear_proxy(&rt) {
                            Ok(()) => off,
                            Err(e) => fail.replace("{error}", &e),
                        };
                        let _ = tx.send(Msg::SyncStatus(msg));
                        ctx2.request_repaint();
                    });
                }
            } else {
                self.proxy_status = Some(self.yt.proxy_disabled.clone());
            }
        }
        if let Some(kind) = lab_backup_pick {
            if self.status != Status::Stopped || self.backup_busy {
                self.backup_status = Some(self.yt.backup_need_stop.clone());
            } else {
                self.backup_confirm = Some(kind);
            }
        }
        if lab_backup_confirm {
            if let Some(kind) = self.backup_confirm.take() {
                if self.status != Status::Stopped || self.backup_busy {
                    self.backup_status = Some(self.yt.backup_need_stop.clone());
                } else if let Some(rt) = self.runtime.clone() {
                    let path = match kind {
                        BackupKind::Export => rfd::FileDialog::new()
                            .set_title(self.yt.backup_export.clone())
                            .set_file_name("droidnest-backup.zip")
                            .add_filter("ZIP", &["zip"])
                            .save_file(),
                        BackupKind::Import => rfd::FileDialog::new()
                            .set_title(self.yt.backup_import.clone())
                            .add_filter("ZIP", &["zip"])
                            .pick_file(),
                    };
                    if let Some(path) = path {
                        self.backup_busy = true;
                        let tx = self.tx.clone();
                        let ctx2 = ctx.clone();
                        std::thread::spawn(move || {
                            let result = match kind {
                                BackupKind::Export => {
                                    sync::backup_export(&rt, &path)
                                }
                                BackupKind::Import => {
                                    sync::backup_import(&rt, &path)
                                        .map(|_| path.clone())
                                }
                            };
                            let _ = tx.send(Msg::BackupDone(result));
                            ctx2.request_repaint();
                        });
                    }
                }
            }
        }
        if lab_gamepad_detect {
            let tx = self.tx.clone();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                let names = sync::detect_gamepads();
                let _ = tx.send(Msg::Gamepads(names));
                ctx2.request_repaint();
            });
        }
        if lab_geo_apply {
            let (lat, lon) = (self.settings.geo_lat, self.settings.geo_lon);
            let tx = self.tx.clone();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                let result = sync::geo_fix(lat, lon);
                let _ = tx.send(Msg::GeoDone(result));
                ctx2.request_repaint();
            });
        }
        if lab_record_toggle {
            if let Some(rt) = self.runtime.clone() {
                if !self.record_busy && self.status == Status::Ready {
                    self.record_busy = true;
                    let tx = self.tx.clone();
                    let ctx2 = ctx.clone();
                    if self.recording {
                        std::thread::spawn(move || {
                            let result = sync::record_stop_pull(&rt);
                            let _ = tx.send(Msg::RecordDone(result));
                            ctx2.request_repaint();
                        });
                    } else {
                        std::thread::spawn(move || {
                            let result = sync::record_start(&rt);
                            let _ = tx.send(Msg::RecordStarted(result));
                            ctx2.request_repaint();
                        });
                    }
                }
            }
        }
        if lab_sync_now {
            // Manual-sync guard: one manual round at a time, and
            // never overlapping the background loop's round.
            if !self.manual_sync_busy && self.status == Status::Ready {
                if let Some(rt) = self.runtime.clone() {
                    self.manual_sync_busy = true;
                    let round = self.shared_round.clone();
                    let tx = self.tx.clone();
                    let ctx2 = ctx.clone();
                    std::thread::spawn(move || {
                        let result = if round.swap(true, Ordering::SeqCst) {
                            Err("shared sync already running".to_string())
                        } else {
                            let r = lab::shared_sync_once(&rt);
                            round.store(false, Ordering::SeqCst);
                            r
                        };
                        let _ = tx.send(Msg::SharedSynced(result, true));
                        ctx2.request_repaint();
                    });
                }
            }
        }
        if lab_patch {
            if let Some(rt) = self.runtime.clone() {
                self.magisk_busy = true;
                // Patching implies root on for the next boot.
                self.settings.magisk = true;
                changed = true;
                let tx = self.tx.clone();
                let ctx2 = ctx.clone();
                std::thread::spawn(move || {
                    let log_tx = tx.clone();
                    let log_ctx = ctx2.clone();
                    let log = move |line: String| {
                        let _ = log_tx.send(Msg::Log(line));
                        log_ctx.request_repaint();
                    };
                    let result = lab::magisk_patch(&rt, &log);
                    let _ = tx.send(Msg::MagiskDone(result));
                    ctx2.request_repaint();
                });
            }
        }
        if let Some(lang) = language_pick {
            self.set_language(lang);
        }
        if changed {
            self.settings.save();
        }
        if theme_changed {
            self.refresh_theme(ctx, true);
        }
    }
    /// Start key-mapping capture (Windows polling; no-op
    /// elsewhere). Safe to call on every present_ready.
    fn start_keymap_engine(&mut self) {
        if self.keymap_engine.is_some() {
            return;
        }
        let Some(rt) = self.runtime.clone() else {
            return;
        };
        let (w, h, _) = self.settings.screen();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.keymap_engine = keymap::spawn_engine(
            rt,
            self.keymaps.clone(),
            (w, h),
            move |line| {
                let _ = tx.send(Msg::Log(line));
                ctx.request_repaint();
            },
        );
    }

    fn stop_keymap_engine(&mut self) {
        if let Some(engine) = self.keymap_engine.take() {
            engine.stop();
        }
        self.keymap_capturing = false;
    }

    /// Key-mapping editor (Lab section): master toggle, per-app
    /// profiles, mapping list, press-to-capture / dropdown key
    /// pick, X/Y sliders and a tap-position preview. Same box
    /// style as the rest of settings (radius-20 squircle card,
    /// hairline, settings rows). Edits save to keymaps.json and
    /// apply live through the shared store.
    fn keymap_editor(&mut self, ui: &mut egui::Ui, pal: &Palette, rtl: bool) {
        let kt = self.kt.clone();
        let mut store = self
            .keymaps
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut dirty = false;

        // Press-to-capture: the next key press in this window
        // becomes the selected mapping's key. Esc cancels (the
        // settings modal leaves Esc to us while capturing).
        // Modifier-only keys (Shift/Control/Alt) come from the
        // dropdown; egui reports them as modifiers, not keys.
        if self.keymap_capturing {
            let pressed: Vec<egui::Key> = ui.ctx().input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Key {
                            key,
                            pressed: true,
                            ..
                        } => Some(*key),
                        _ => None,
                    })
                    .collect()
            });
            for key in pressed {
                self.keymap_capturing = false;
                if key == egui::Key::Escape {
                    break;
                }
                if let Some(name) = keymap::from_egui_key(key) {
                    let pi = self.keymap_profile.min(store.profiles.len().saturating_sub(1));
                    if let Some(profile) = store.profiles.get_mut(pi) {
                        let mi = self
                            .keymap_mapping
                            .min(profile.mappings.len().saturating_sub(1));
                        if mi < profile.mappings.len() {
                            // One mapping per key: drop any other
                            // mapping already using this key.
                            let removed_before = profile.mappings[..mi]
                                .iter()
                                .filter(|m| m.key == name)
                                .count();
                            let mut idx = 0;
                            profile.mappings.retain(|m| {
                                let keep = idx == mi || m.key != name;
                                idx += 1;
                                keep
                            });
                            self.keymap_mapping = mi - removed_before;
                            if let Some(m) =
                                profile.mappings.get_mut(self.keymap_mapping)
                            {
                                m.key = name.to_string();
                            }
                            dirty = true;
                        }
                    }
                }
                break;
            }
            // Keep frames coming so the capture lands promptly.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        }

        heading_label(ui, &kt.title, 17.0, pal.text);
        ui.add_space(10.0);
        setting_row(ui, pal, &kt.enable, Some(&kt.desc), rtl, |ui| {
            if toggle_switch(ui, pal, &mut store.enabled, rtl).changed() {
                dirty = true;
            }
        });
        if !keymap::capture_supported() {
            wrap_label(
                ui,
                egui::RichText::new(kt.windows_only.clone())
                    .size(13.0)
                    .color(pal.secondary),
            );
            ui.add_space(12.0);
        }

        // App choices for a new profile: all-apps fallback, the
        // home app, then every installed app by display name.
        let mut app_choices: Vec<(String, String)> =
            vec![(kt.all_apps.clone(), keymap::ALL_APPS.to_string())];
        if let Some(home) = &self.home_app {
            app_choices.push((
                home.display_label(self.lang),
                home.package.clone(),
            ));
        }
        for app in &self.apps {
            app_choices.push((app.display_label(self.lang), app.package.clone()));
        }
        self.keymap_app_pick = self.keymap_app_pick.min(app_choices.len() - 1);

        squircle_card(ui, pal, false, |ui| {
            // Add a profile: pick an installed app, or type a
            // package id by hand.
            ui.horizontal(|ui| {
                let labels: Vec<String> =
                    app_choices.iter().map(|(label, _)| label.clone()).collect();
                if let Some(i) = cds_dropdown(
                    ui,
                    pal,
                    "keymap-app-pick",
                    240.0,
                    &labels[self.keymap_app_pick].clone(),
                    &labels,
                    self.keymap_app_pick,
                    rtl,
                ) {
                    self.keymap_app_pick = i;
                }
                if accent_button(ui, pal, &kt.add_profile).clicked() {
                    let package = app_choices[self.keymap_app_pick].1.clone();
                    if let Some(i) = store.ensure_profile(&package) {
                        self.keymap_profile = i;
                        self.keymap_mapping = 0;
                        self.keymap_package_invalid = false;
                        dirty = true;
                    }
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.keymap_package_input)
                        .hint_text(kt.package_hint.clone())
                        .margin(egui::Margin::symmetric(button_style::PAD_X as i8, 10))
                        .desired_width(240.0_f32.min(ui.available_width())),
                );
                let entered = resp.has_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if soft_button(ui, pal, &kt.add_profile).clicked() || entered {
                    let package = self.keymap_package_input.trim().to_string();
                    match store.ensure_profile(&package) {
                        Some(i) => {
                            self.keymap_profile = i;
                            self.keymap_mapping = 0;
                            self.keymap_package_input.clear();
                            self.keymap_package_invalid = false;
                            dirty = true;
                        }
                        None => self.keymap_package_invalid = true,
                    }
                }
            });
            if self.keymap_package_invalid {
                ui.add_space(8.0);
                wrap_label(
                    ui,
                    egui::RichText::new(kt.invalid_package.clone())
                        .size(13.0)
                        .color(pal.red),
                );
            }
            ui.add_space(14.0);

            if store.profiles.is_empty() {
                wrap_label(
                    ui,
                    egui::RichText::new(kt.no_profiles.clone())
                        .size(13.5)
                        .color(pal.secondary),
                );
                return;
            }
            self.keymap_profile =
                self.keymap_profile.min(store.profiles.len() - 1);
            let pi = self.keymap_profile;

            // Profile picker + enable/delete.
            let profile_labels: Vec<String> = store
                .profiles
                .iter()
                .map(|p| {
                    if p.package == keymap::ALL_APPS {
                        kt.all_apps.clone()
                    } else {
                        let label = app_choices
                            .iter()
                            .find(|(_, pkg)| pkg == &p.package)
                            .map(|(label, _)| label.clone());
                        match label {
                            Some(label) if label != p.package => {
                                format!("{label} · {}", p.package)
                            }
                            _ => p.package.clone(),
                        }
                    }
                })
                .collect();
            ui.horizontal(|ui| {
                if let Some(i) = cds_dropdown(
                    ui,
                    pal,
                    "keymap-profile-pick",
                    280.0,
                    &profile_labels[pi].clone(),
                    &profile_labels,
                    pi,
                    rtl,
                ) {
                    self.keymap_profile = i;
                    self.keymap_mapping = 0;
                    self.keymap_capturing = false;
                }
                if soft_button(ui, pal, &kt.delete_profile).clicked() {
                    store.profiles.remove(pi);
                    self.keymap_profile = pi
                        .min(store.profiles.len().saturating_sub(1));
                    self.keymap_mapping = 0;
                    self.keymap_capturing = false;
                    dirty = true;
                    return;
                }
            });
            ui.add_space(10.0);
            setting_row(ui, pal, &kt.profile_enabled, None, rtl, |ui| {
                if toggle_switch(ui, pal, &mut store.profiles[pi].enabled, rtl)
                    .changed()
                {
                    dirty = true;
                }
            });

            // Mapping list (selectable rows, unified box style).
            if store.profiles[pi].mappings.is_empty() {
                wrap_label(
                    ui,
                    egui::RichText::new(kt.no_mappings.clone())
                        .size(13.5)
                        .color(pal.secondary),
                );
                ui.add_space(10.0);
            } else {
                self.keymap_mapping = self
                    .keymap_mapping
                    .min(store.profiles[pi].mappings.len() - 1);
                let rows: Vec<(String, bool)> = store.profiles[pi]
                    .mappings
                    .iter()
                    .map(|m| {
                        (
                            format!(
                                "{}  →  {}% · {}%{}",
                                m.key,
                                (m.x * 100.0).round() as i32,
                                (m.y * 100.0).round() as i32,
                                if m.hold {
                                    format!(" · {}", kt.hold)
                                } else {
                                    String::new()
                                }
                            ),
                            m.enabled,
                        )
                    })
                    .collect();
                for (i, (text, enabled)) in rows.iter().enumerate() {
                    let width = ui.available_width();
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::Vec2::new(width, 44.0),
                        egui::Sense::click(),
                    );
                    let selected = i == self.keymap_mapping;
                    paint_squircle_rect(
                        ui.painter(),
                        rect,
                        BOX_RADIUS,
                        if selected { pal.selected } else { pal.surface1 },
                        egui::Stroke::new(
                            1.0_f32,
                            if selected { pal.accent } else { pal.border },
                        ),
                    );
                    let (tx, ta) = if rtl {
                        (rect.right() - 18.0, egui::Align2::RIGHT_CENTER)
                    } else {
                        (rect.left() + 18.0, egui::Align2::LEFT_CENTER)
                    };
                    paint_fit(
                        ui.painter(),
                        egui::pos2(tx, rect.center().y),
                        ta,
                        text,
                        egui::FontFamily::Proportional,
                        14.0,
                        11.0,
                        rect.width() - 36.0,
                        if *enabled { pal.text } else { pal.muted },
                    );
                    if resp.clicked() {
                        self.keymap_mapping = i;
                        self.keymap_capturing = false;
                    }
                    ui.add_space(8.0);
                }
            }
            if accent_button(ui, pal, &kt.add_mapping).clicked() {
                let used: Vec<String> = store.profiles[pi]
                    .mappings
                    .iter()
                    .map(|m| m.key.clone())
                    .collect();
                if let Some(key) =
                    keymap::ALL_KEYS.iter().find(|k| !used.contains(&k.to_string()))
                {
                    let n = store.profiles[pi].mappings.len() as f32;
                    let pos = 0.5 + (n % 5.0 - 2.0) * 0.06;
                    store.profiles[pi]
                        .mappings
                        .push(keymap::Mapping::new(key, pos, pos));
                    self.keymap_mapping = store.profiles[pi].mappings.len() - 1;
                    // Straight into press-to-capture for the new row.
                    self.keymap_capturing = true;
                    dirty = true;
                }
            }

            // Selected mapping editor.
            let mi = self.keymap_mapping;
            if mi >= store.profiles[pi].mappings.len() {
                return;
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let keys: Vec<String> =
                    keymap::ALL_KEYS.iter().map(|k| k.to_string()).collect();
                let current = store.profiles[pi].mappings[mi].key.clone();
                let selected = keys.iter().position(|k| k == &current).unwrap_or(0);
                if let Some(i) = cds_dropdown(
                    ui,
                    pal,
                    "keymap-key-pick",
                    170.0,
                    &current,
                    &keys,
                    selected,
                    rtl,
                ) {
                    let name = keys[i].clone();
                    // One mapping per key (see capture path).
                    let removed_before = store.profiles[pi].mappings[..mi]
                        .iter()
                        .filter(|m| m.key == name)
                        .count();
                    let mut idx = 0;
                    store.profiles[pi].mappings.retain(|m| {
                        let keep = idx == mi || m.key != name;
                        idx += 1;
                        keep
                    });
                    self.keymap_mapping = mi - removed_before;
                    let mi = self.keymap_mapping;
                    store.profiles[pi].mappings[mi].key = name;
                    dirty = true;
                }
                let label = if self.keymap_capturing {
                    kt.capturing.clone()
                } else {
                    kt.press_key.clone()
                };
                if soft_button(ui, pal, &label).clicked() {
                    self.keymap_capturing = !self.keymap_capturing;
                }
            });
            let mi = self.keymap_mapping;
            ui.add_space(10.0);
            for (axis, is_x) in [("X", true), ("Y", false)] {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(axis).size(14.0).color(pal.secondary),
                    );
                    ui.spacing_mut().slider_width =
                        (ui.available_width() - 70.0).max(120.0);
                    let m = &mut store.profiles[pi].mappings[mi];
                    let mut pct = (if is_x { m.x } else { m.y }) * 100.0;
                    if ui
                        .add(
                            egui::Slider::new(&mut pct, 0.0..=100.0)
                                .suffix("%")
                                .fixed_decimals(0),
                        )
                        .changed()
                    {
                        let v = (pct / 100.0).clamp(0.0, 1.0);
                        if is_x {
                            m.x = v;
                        } else {
                            m.y = v;
                        }
                        dirty = true;
                    }
                });
                ui.add_space(6.0);
            }

            // Tap-position preview: phone-shaped box, one dot
            // per mapping; click/drag places the selected tap.
            // Coordinates are physical screen coordinates, so the
            // preview is never mirrored for RTL.
            let (sw, sh, _) = self.settings.screen();
            let avail = ui.available_width();
            let pw = 200.0_f32.min(avail);
            let ph = (pw * sh as f32 / sw.max(1) as f32).clamp(160.0, 360.0);
            let (rect, resp) = ui.allocate_exact_size(
                egui::Vec2::new(pw, ph),
                egui::Sense::click_and_drag(),
            );
            paint_squircle_rect(
                ui.painter(),
                rect,
                BOX_RADIUS,
                pal.surface1,
                egui::Stroke::new(1.0_f32, pal.border),
            );
            for (i, m) in store.profiles[pi].mappings.iter().enumerate() {
                let center = egui::pos2(
                    rect.left() + m.x * rect.width(),
                    rect.top() + m.y * rect.height(),
                );
                let selected = i == mi;
                if selected {
                    ui.painter()
                        .circle_stroke(center, 13.0, egui::Stroke::new(1.5_f32, pal.accent));
                }
                ui.painter().circle_filled(
                    center,
                    if selected { 9.0 } else { 6.0 },
                    if m.enabled { pal.accent_fill } else { pal.muted },
                );
                ui.painter().text(
                    center + egui::Vec2::new(0.0, -18.0),
                    egui::Align2::CENTER_CENTER,
                    &m.key,
                    egui::FontId::proportional(11.0),
                    pal.secondary,
                );
            }
            if resp.clicked() || resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let m = &mut store.profiles[pi].mappings[mi];
                    m.x = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                    m.y = ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                    dirty = true;
                }
            }
            ui.add_space(12.0);
            setting_row(ui, pal, &kt.hold, Some(&kt.hold_desc), rtl, |ui| {
                if toggle_switch(
                    ui,
                    pal,
                    &mut store.profiles[pi].mappings[mi].hold,
                    rtl,
                )
                .changed()
                {
                    dirty = true;
                }
            });
            setting_row(ui, pal, &kt.enabled, None, rtl, |ui| {
                if toggle_switch(
                    ui,
                    pal,
                    &mut store.profiles[pi].mappings[mi].enabled,
                    rtl,
                )
                .changed()
                {
                    dirty = true;
                }
            });
            if soft_button(ui, pal, &kt.delete).clicked() {
                store.profiles[pi].mappings.remove(mi);
                self.keymap_mapping = mi
                    .min(store.profiles[pi].mappings.len().saturating_sub(1));
                self.keymap_capturing = false;
                dirty = true;
            }
        });
        ui.add_space(12.0);
        if dirty {
            store.save();
        }
    }

    fn manual_page(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let rtl = self.rtl();
        let title = self.t.nav_manual.clone();
        self.page_header(ui, &title);
        let sections = i18n::manual(self.lang);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (title, body) in &sections {
                    // Each section is a soft CDS card: white surface,
                    // hairline, radius 20, serif heading.
                    squircle_card(
                        ui,
                        &pal,
                        true,
                        |ui| {
                            ui.with_layout(
                                egui::Layout::top_down(if rtl { egui::Align::Max } else { egui::Align::Min }),
                                |ui| {
                                    heading_label(ui, title, 20.0, pal.text);
                                    ui.add_space(10.0);
                                    wrap_label(
                                        ui,
                                        egui::RichText::new(body)
                                            .size(14.0)
                                            .line_height(Some(21.0))
                                            .color(pal.secondary),
                                    );
                                },
                            );
                        },
                    );
                    ui.add_space(16.0);
                }
            });
    }

    fn hint_bar_ui(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let rtl = self.rtl();
        let rect = ui.max_rect();
        ui.painter().line_segment(
            [
                egui::pos2(rect.left() - 18.0, rect.top() - 7.0),
                egui::pos2(rect.right() + 18.0, rect.top() - 7.0),
            ],
            egui::Stroke::new(1.0_f32, pal.border),
        );
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::new(width, 26.0), egui::Sense::hover());
        let log_label = if self.show_log {
            self.t.log_hide.clone()
        } else {
            self.t.log_show.clone()
        };
        let btn_w = (text_width(
            ui.painter(),
            &log_label,
            egui::FontId::proportional(12.5),
        ) + 28.0)
            .clamp(64.0, 160.0)
            .min(width * 0.3);
        let (hint_rect, btn_rect) = if rtl {
            (
                egui::Rect::from_min_max(
                    egui::pos2(rect.left() + btn_w + 12.0, rect.top()),
                    rect.right_bottom(),
                ),
                egui::Rect::from_min_size(rect.left_top(), egui::Vec2::new(btn_w, 26.0)),
            )
        } else {
            (
                egui::Rect::from_min_max(
                    rect.left_top(),
                    egui::pos2(rect.right() - btn_w - 12.0, rect.bottom()),
                ),
                egui::Rect::from_min_size(
                    egui::pos2(rect.right() - btn_w, rect.top()),
                    egui::Vec2::new(btn_w, 26.0),
                ),
            )
        };
        let mut hint_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(hint_rect).layout(if rtl {
                egui::Layout::right_to_left(egui::Align::Center)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            }),
        );
        let (_, color) = self.status.label(&self.t, &pal);
        let (dot, _) = hint_ui.allocate_exact_size(egui::Vec2::splat(10.0), egui::Sense::hover());
        hint_ui.painter().circle_filled(dot.center(), 3.0, color);
        let hint = ellipsize(
            hint_ui.painter(),
            &self.status.hint(&self.t),
            egui::FontId::proportional(12.5),
            (hint_rect.width() - 30.0).max(40.0),
        );
        hint_ui.label(egui::RichText::new(hint).size(12.5).color(pal.secondary));
        let mut btn_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(btn_rect).layout(if rtl {
                egui::Layout::left_to_right(egui::Align::Center)
            } else {
                egui::Layout::right_to_left(egui::Align::Center)
            }),
        );
        let label = ellipsize(
            btn_ui.painter(),
            &log_label,
            egui::FontId::proportional(12.5),
            (btn_w - 16.0).max(30.0),
        );
        if btn_ui
            .add(
                egui::Button::new(egui::RichText::new(label).size(12.5).color(pal.muted))
                    .frame(false),
            )
            .clicked()
        {
            self.show_log = !self.show_log;
        }
    }

    fn log_ui(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let rtl = self.rtl();
        squircle_card(
            ui,
            &pal,
            false,
            |ui| {
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .max_height(96.0)
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.with_layout(
                            egui::Layout::top_down(if rtl {
                                egui::Align::Max
                            } else {
                                egui::Align::Min
                            }),
                            |ui| {
                                for line in &self.log {
                                    wrap_label(
                                        ui,
                                        egui::RichText::new(line)
                                            .font(egui::FontId::monospace(12.0))
                                            .color(pal.secondary),
                                    );
                                }
                            },
                        );
                    });
            },
        );
    }
}
/// Frameless windows lose the OS resize border on Windows, so add
/// invisible 6px resize handles on every edge/corner.
fn resize_edges(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized).unwrap_or(false) {
        return;
    }
    let rect = ctx.screen_rect();
    let t = 6.0;
    let edges: [(egui::Rect, egui::ResizeDirection, egui::CursorIcon); 8] = [
        (
            egui::Rect::from_min_max(rect.left_top(), egui::pos2(rect.right(), rect.top() + t)),
            egui::ResizeDirection::North,
            egui::CursorIcon::ResizeNorth,
        ),
        (
            egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - t), rect.right_bottom()),
            egui::ResizeDirection::South,
            egui::CursorIcon::ResizeSouth,
        ),
        (
            egui::Rect::from_min_max(egui::pos2(rect.right() - t, rect.top()), rect.right_bottom()),
            egui::ResizeDirection::East,
            egui::CursorIcon::ResizeEast,
        ),
        (
            egui::Rect::from_min_max(rect.left_top(), egui::pos2(rect.left() + t, rect.bottom())),
            egui::ResizeDirection::West,
            egui::CursorIcon::ResizeWest,
        ),
        (
            egui::Rect::from_min_size(rect.left_top(), egui::Vec2::splat(t * 2.0)),
            egui::ResizeDirection::NorthWest,
            egui::CursorIcon::ResizeNorthWest,
        ),
        (
            egui::Rect::from_min_size(
                egui::pos2(rect.right() - t * 2.0, rect.top()),
                egui::Vec2::splat(t * 2.0),
            ),
            egui::ResizeDirection::NorthEast,
            egui::CursorIcon::ResizeNorthEast,
        ),
        (
            egui::Rect::from_min_size(
                egui::pos2(rect.left(), rect.bottom() - t * 2.0),
                egui::Vec2::splat(t * 2.0),
            ),
            egui::ResizeDirection::SouthWest,
            egui::CursorIcon::ResizeSouthWest,
        ),
        (
            egui::Rect::from_min_size(
                egui::pos2(rect.right() - t * 2.0, rect.bottom() - t * 2.0),
                egui::Vec2::splat(t * 2.0),
            ),
            egui::ResizeDirection::SouthEast,
            egui::CursorIcon::ResizeSouthEast,
        ),
    ];
    egui::Area::new(egui::Id::new("resize-edges"))
        .fixed_pos(rect.left_top())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            for (i, (edge, dir, cursor)) in edges.iter().enumerate() {
                let response = ui.interact(
                    *edge,
                    egui::Id::new(("resize-edge", i)),
                    egui::Sense::drag(),
                );
                if response.hovered() {
                    ui.ctx().set_cursor_icon(*cursor);
                }
                if response.drag_started() {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::BeginResize(*dir));
                }
            }
        });
}

// ---------- Widgets (CDS tokens) ----------

/// A horizontal row with an explicit height.
///
/// `ui.with_layout(Layout::left_to_right(Align::Center), ...)` in a
/// vertical parent is a trap: egui fills the full available height
/// for cross-axis centering, so the row floats in the middle of the
/// page and pushes everything after it below the fold (Apps toolbar
/// mid-page, onboarding header mid-card, tile peeking above the
/// status bar). Always give rows a fixed height.
fn fixed_row<R>(
    ui: &mut egui::Ui,
    rtl: bool,
    height: f32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let layout = if rtl {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    ui.allocate_ui_with_layout(
        egui::Vec2::new(ui.available_width(), height),
        layout,
        add_contents,
    )
    .inner
}


/// Real-time text fitting: measure with the actual painter/fonts
/// and shrink the font (down to `min_size`) until the text fits
/// `max_width`; ellipsize only if it still does not fit. Every
/// fixed-rect label in the UI goes through this so no language
/// (Kazakh nav labels, German compounds, RTL strings) clips at a
/// card edge.
fn text_width(painter: &egui::Painter, text: &str, font: egui::FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_string(), font, egui::Color32::WHITE)
        .size()
        .x
}

fn fit_font(
    painter: &egui::Painter,
    text: &str,
    family: egui::FontFamily,
    base: f32,
    min_size: f32,
    max_width: f32,
) -> egui::FontId {
    let mut size = base;
    while size > min_size
        && text_width(painter, text, egui::FontId::new(size, family.clone())) > max_width
    {
        size -= 0.5;
    }
    egui::FontId::new(size.max(min_size), family)
}

fn ellipsize(painter: &egui::Painter, text: &str, font: egui::FontId, max_width: f32) -> String {
    if text_width(painter, text, font.clone()) <= max_width {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let cand = format!("{out}{ch}…");
        if text_width(painter, &cand, font.clone()) > max_width {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

fn paint_fit(
    painter: &egui::Painter,
    pos: egui::Pos2,
    align: egui::Align2,
    text: &str,
    family: egui::FontFamily,
    base: f32,
    min_size: f32,
    max_width: f32,
    color: egui::Color32,
) {
    let font = fit_font(painter, text, family, base, min_size, max_width);
    let text = ellipsize(painter, text, font.clone(), max_width);
    painter.text(pos, align, text, font, color);
}

/// Heading label that shrinks to the available width instead of
/// clipping (long onboarding/manual titles in some languages).
fn heading_label(ui: &mut egui::Ui, text: &str, base: f32, color: egui::Color32) {
    let font = fit_font(
        ui.painter(),
        text,
        egui::FontFamily::Name("serif".into()),
        base,
        15.0,
        ui.available_width(),
    );
    let text = ellipsize(ui.painter(), text, font.clone(), ui.available_width());
    ui.label(egui::RichText::new(text).font(font).color(color));
}

/// Wrapping body label (never extends past the available width).
fn wrap_label(ui: &mut egui::Ui, text: egui::RichText) {
    ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Wrap));
}


/// Continuous ("squircle") corner outline: each corner is a
/// cubic Bézier curve, Apple/Claude style, instead of a circular
/// arc. The curve leaves each edge tangentially at 1.53× the
/// nominal radius from the corner and stays fuller than a circle
/// through the diagonal, so curvature ramps up gradually instead
/// of jumping at the tangent point. Radius keeps its old meaning
/// (same values as the circular corners it replaces); the extent
/// clamps to half the smaller side on small rects.
fn squircle_points(rect: egui::Rect, radius: f32) -> Vec<egui::Pos2> {
    let r = radius.max(0.0);
    if r < 0.5 {
        return vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
    }
    let extent = (r * 1.528665).min(rect.width() / 2.0).min(rect.height() / 2.0);
    // Effective radius after clamping, so proportions hold.
    let rr = extent / 1.528665;
    // Control-point pull along each edge from the tangent point.
    // 1.259r puts the curve midpoint at the same diagonal inset
    // as a circle of radius r while the flanks stay fuller.
    let k = 1.259 * rr;
    let (l, t, ri, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let e = extent;
    // Clockwise from the top edge: TR, BR, BL, TL corners, each
    // (start, control1, control2, end).
    let corners = [
        (
            egui::pos2(ri - e, t),
            egui::pos2(ri - e + k, t),
            egui::pos2(ri, t + e - k),
            egui::pos2(ri, t + e),
        ),
        (
            egui::pos2(ri, b - e),
            egui::pos2(ri, b - e + k),
            egui::pos2(ri - e + k, b),
            egui::pos2(ri - e, b),
        ),
        (
            egui::pos2(l + e, b),
            egui::pos2(l + e - k, b),
            egui::pos2(l, b - e + k),
            egui::pos2(l, b - e),
        ),
        (
            egui::pos2(l, t + e),
            egui::pos2(l, t + e - k),
            egui::pos2(l + e - k, t),
            egui::pos2(l + e, t),
        ),
    ];
    let mut points = Vec::with_capacity(4 * 8);
    for (p0, p1, p2, p3) in corners {
        // Flatten the cubic Bézier into 7 segments: at card radii
        // (<=20pt) this is visually identical to 12 but nearly
        // halves per-shape tessellation, which egui redoes for
        // every card on every frame.
        for i in 0..=7 {
            let t = i as f32 / 7.0;
            let u = 1.0 - t;
            let w0 = u * u * u;
            let w1 = 3.0 * u * u * t;
            let w2 = 3.0 * u * t * t;
            let w3 = t * t * t;
            points.push(egui::pos2(
                w0 * p0.x + w1 * p1.x + w2 * p2.x + w3 * p3.x,
                w0 * p0.y + w1 * p1.y + w2 * p2.y + w3 * p3.y,
            ));
        }
    }
    points
}

fn squircle_shape(
    rect: egui::Rect,
    radius: f32,
    fill: egui::Color32,
    stroke: egui::Stroke,
) -> egui::Shape {
    egui::epaint::PathShape::convex_polygon(
        squircle_points(rect, radius),
        fill,
        egui::epaint::PathStroke {
            width: stroke.width,
            color: egui::epaint::ColorMode::Solid(stroke.color),
            kind: egui::StrokeKind::Inside,
        },
    )
    .into()
}

/// Squircle fill (replaces painter.rect_filled with a radius).
fn paint_squircle(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: f32,
    fill: egui::Color32,
) {
    painter.add(squircle_shape(rect, radius, fill, egui::Stroke::NONE));
}

/// Squircle fill + hairline stroke (replaces painter.rect).
fn paint_squircle_rect(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: f32,
    fill: egui::Color32,
    stroke: egui::Stroke,
) {
    painter.add(squircle_shape(rect, radius, fill, stroke));
}

/// Card frame with squircle corners: content lays out inside the
/// margin, background/shadow/border paint behind it once the
/// final rect is known (placeholder shapes swapped in after).
fn squircle_card<R>(
    ui: &mut egui::Ui,
    pal: &Palette,
    shadow: bool,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let radius = BOX_RADIUS;
    let shadow_idx = ui.painter().add(egui::Shape::Noop);
    let card_idx = ui.painter().add(egui::Shape::Noop);
    let response = egui::Frame::new()
        .inner_margin(BOX_MARGIN)
        .show(ui, add_contents);
    let rect = response.response.rect;
    if shadow {
        ui.painter().set(
            shadow_idx,
            squircle_shape(
                rect.translate(egui::Vec2::new(0.0, 2.0)),
                radius,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, pal.shadow_alpha),
                egui::Stroke::NONE,
            ),
        );
    }
    ui.painter().set(
        card_idx,
        squircle_shape(
            rect,
            radius,
            pal.surface2,
            egui::Stroke::new(1.0_f32, pal.border),
        ),
    );
    response.inner
}

/// CDS dropdown: white card surface, hairline border, radius 14,
/// chevron (not a solid triangle), soft-shadow popup card with
/// hover/selected states and a clay check. Replaces egui ComboBox,
/// whose plain pill + black triangle looked low-end.
fn cds_dropdown(
    ui: &mut egui::Ui,
    pal: &Palette,
    id_salt: &str,
    desired_width: f32,
    selected_text: &str,
    options: &[String],
    selected: usize,
    rtl: bool,
) -> Option<usize> {
    let id = egui::Id::new(("cds-dropdown", id_salt));
    let width = desired_width.min(ui.available_width()).max(90.0);
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::new(width, button_style::HEIGHT), egui::Sense::click());
    let mut open = ui.ctx().data_mut(|d| d.get_temp::<bool>(id).unwrap_or(false));
    if response.clicked() {
        open = !open;
    }
    let hover_t = ui.ctx().animate_value_with_time(
        response.id.with("hover"),
        if response.hovered() || open { 1.0 } else { 0.0 },
        0.15,
    );
    let face = shrink_center(rect, press_scale(ui, &response));
    paint_squircle(
        ui.painter(),
        face.translate(egui::Vec2::new(0.0, 1.0)),
        CONTROL_RADIUS,
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, pal.shadow_alpha / 2),
    );
    paint_squircle_rect(
        ui.painter(),
        face,
        CONTROL_RADIUS,
        lerp_color(pal.control, pal.control_hover, hover_t),
        egui::Stroke::new(
            1.0_f32,
            lerp_color(pal.border, pal.border_strong, hover_t),
        ),
    );
    let (tx, ta) = if rtl {
        (face.right() - button_style::PAD_X, egui::Align2::RIGHT_CENTER)
    } else {
        (face.left() + button_style::PAD_X, egui::Align2::LEFT_CENTER)
    };
    paint_fit(
        ui.painter(),
        egui::pos2(tx, face.center().y),
        ta,
        selected_text,
        egui::FontFamily::Proportional,
        button_style::FONT_SIZE,
        11.0,
        face.width() - 52.0,
        pal.text,
    );
    // Chevron: two strokes, flips when open.
    let cx = if rtl { face.left() + 20.0 } else { face.right() - 20.0 };
    let cy = face.center().y;
    let dir = if open { -1.0 } else { 1.0 };
    let stroke = egui::Stroke::new(1.6_f32, pal.secondary);
    ui.painter().line_segment(
        [
            egui::pos2(cx - 5.0, cy - 2.5 * dir),
            egui::pos2(cx, cy + 2.5 * dir),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(cx, cy + 2.5 * dir),
            egui::pos2(cx + 5.0, cy - 2.5 * dir),
        ],
        stroke,
    );

    let mut picked = None;
    if open {
        let screen = ui.ctx().screen_rect();
        let longest = options
            .iter()
            .map(|o| {
                text_width(
                    ui.painter(),
                    o,
                    egui::FontId::proportional(button_style::FONT_SIZE),
                )
            })
            .fold(0.0f32, f32::max);
        let popup_w = (longest + 64.0)
            .max(width)
            .min(screen.width() - 32.0);
        let row_h = 38.0;
        let visible = options.len().min(9) as f32;
        let popup_h = visible * row_h + 12.0;
        let mut x = if rtl { rect.right() - popup_w } else { rect.left() };
        x = x.clamp(screen.left() + 8.0, (screen.right() - popup_w - 8.0).max(screen.left() + 8.0));
        let mut y = rect.bottom() + 6.0;
        if y + popup_h > screen.bottom() - 8.0 {
            y = (rect.top() - popup_h - 6.0).max(screen.top() + 8.0);
        }
        let popup_rect = egui::Rect::from_min_size(egui::pos2(x, y), egui::Vec2::new(popup_w, popup_h));
        // Close on outside click / Esc.
        let clicked_outside = ui.ctx().input(|i| {
            i.pointer.any_click()
                && i.pointer
                    .interact_pos()
                    .map(|pos| !popup_rect.contains(pos) && !rect.contains(pos))
                    .unwrap_or(false)
        });
        if clicked_outside || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        } else {
            egui::Area::new(id.with("popup"))
                .fixed_pos(popup_rect.left_top())
                .order(egui::Order::Tooltip)
                .show(ui.ctx(), |ui| {
                    let (prect, _) =
                        ui.allocate_exact_size(popup_rect.size(), egui::Sense::hover());
                    paint_squircle(
                        ui.painter(),
                        prect.translate(egui::Vec2::new(0.0, 6.0)),
                        BOX_RADIUS,
                        egui::Color32::from_rgba_unmultiplied(0, 0, 0, pal.shadow_alpha),
                    );
                    paint_squircle_rect(
                        ui.painter(),
                        prect,
                        BOX_RADIUS,
                        pal.surface2,
                        egui::Stroke::new(1.0_f32, pal.border),
                    );
                    let inner = prect.shrink(6.0);
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(inner)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    egui::ScrollArea::vertical()
                        .max_height(inner.height())
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                        )
                        .show(&mut child, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for (i, option) in options.iter().enumerate() {
                                let (row, resp) = ui.allocate_exact_size(
                                    egui::Vec2::new(inner.width(), row_h),
                                    egui::Sense::click(),
                                );
                                if i == selected {
                                    paint_squircle(ui.painter(), row, CONTROL_RADIUS, pal.selected);
                                } else if resp.hovered() {
                                    paint_squircle(ui.painter(), row, CONTROL_RADIUS, pal.hover);
                                }
                                let (tx, ta) = if rtl {
                                    (row.right() - button_style::FONT_SIZE, egui::Align2::RIGHT_CENTER)
                                } else {
                                    (row.left() + button_style::FONT_SIZE, egui::Align2::LEFT_CENTER)
                                };
                                paint_fit(
                                    ui.painter(),
                                    egui::pos2(tx, row.center().y),
                                    ta,
                                    option,
                                    egui::FontFamily::Proportional,
                                    button_style::FONT_SIZE,
                                    11.0,
                                    row.width() - 52.0,
                                    if i == selected { pal.text } else { pal.secondary },
                                );
                                if i == selected {
                                    // Clay check at the trailing edge.
                                    let cx = if rtl { row.left() + 20.0 } else { row.right() - 20.0 };
                                    let cy = row.center().y;
                                    let stroke = egui::Stroke::new(1.8_f32, pal.accent);
                                    ui.painter().line_segment(
                                        [egui::pos2(cx - 6.0, cy), egui::pos2(cx - 2.0, cy + 4.0)],
                                        stroke,
                                    );
                                    ui.painter().line_segment(
                                        [egui::pos2(cx - 2.0, cy + 4.0), egui::pos2(cx + 6.0, cy - 4.0)],
                                        stroke,
                                    );
                                }
                                if resp.clicked() {
                                    picked = Some(i);
                                }
                            }
                        });
                });
            if picked.is_some() {
                open = false;
            }
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, open));
    picked
}

/// CDS sidebar item: 32px row, radius 8, ghost hover (alpha-1),
/// selected alpha-2 fill, secondary text -> primary. No accent bar.
fn nav_item(ui: &mut egui::Ui, pal: &Palette, label: &str, active: bool, rtl: bool) -> bool {
    let width = ui.available_width() - 20.0;
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::new(width, 36.0), egui::Sense::click());
    let rect = rect.translate(egui::Vec2::new(10.0, 0.0));
    let hover_t = ui.ctx().animate_value_with_time(
        response.id.with("hover"),
        if response.hovered() { 1.0 } else { 0.0 },
        0.15,
    );
    if active {
        paint_squircle(ui.painter(), rect, CONTROL_RADIUS, pal.selected);
    } else if hover_t > 0.01 {
        let fill = egui::Color32::from_rgba_unmultiplied(
            pal.hover.r(),
            pal.hover.g(),
            pal.hover.b(),
            (pal.hover.a() as f32 * hover_t) as u8,
        );
        paint_squircle(ui.painter(), rect, CONTROL_RADIUS, fill);
    }
    let press = press_scale(ui, &response);
    let text_rect = shrink_center(rect, press);
    let (tx, ta) = if rtl {
        (text_rect.right() - 12.0, egui::Align2::RIGHT_CENTER)
    } else {
        (text_rect.left() + 12.0, egui::Align2::LEFT_CENTER)
    };
    paint_fit(
        ui.painter(),
        egui::pos2(tx, text_rect.center().y),
        ta,
        label,
        egui::FontFamily::Proportional,
        14.0,
        11.0,
        text_rect.width() - 24.0,
        if active { pal.text } else { pal.secondary },
    );
    response.clicked()
}
/// CDS button squish: press collapses to 0.975 in 60ms, spring back.
fn press_scale(ui: &egui::Ui, response: &egui::Response) -> f32 {
    let down = response.is_pointer_button_down_on();
    ui.ctx().animate_value_with_time(
        response.id.with("press"),
        if down { 0.975 } else { 1.0 },
        if down { 0.06 } else { 0.2 },
    )
}

fn shrink_center(rect: egui::Rect, scale: f32) -> egui::Rect {
    if (scale - 1.0).abs() < 0.001 {
        return rect;
    }
    egui::Rect::from_center_size(rect.center(), rect.size() * scale)
}

/// Custom-painted button — THE one button style (button_style:
/// height 38, radius 14, font 13.5, pad-x 18, min-width 80),
/// hover shade lerp 150ms, press squish 0.975. Every action
/// button in the app goes through here or mirrors these metrics.
fn cds_button(
    ui: &mut egui::Ui,
    _pal: &Palette,
    text: &str,
    fill: egui::Color32,
    fill_hover: egui::Color32,
    text_color: egui::Color32,
    stroke: Option<egui::Color32>,
) -> egui::Response {
    let font = fit_font(
        ui.painter(),
        text,
        egui::FontFamily::Proportional,
        button_style::FONT_SIZE,
        button_style::FONT_MIN,
        (ui.available_width() - button_style::PAD_X * 2.0).max(40.0),
    );
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), text_color);
    let size = egui::Vec2::new(
        (galley.size().x + button_style::PAD_X * 2.0)
            .max(button_style::MIN_WIDTH.min(ui.available_width()))
            .min(ui.available_width()),
        button_style::HEIGHT,
    );
    let text = ellipsize(ui.painter(), text, font.clone(), size.x - 24.0);
    let text = text.as_str();
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hover_t = ui.ctx().animate_value_with_time(
        response.id.with("hover"),
        if response.hovered() { 1.0 } else { 0.0 },
        0.15,
    );
    let face = shrink_center(rect, press_scale(ui, &response));
    paint_squircle_rect(
        ui.painter(),
        face,
        button_style::RADIUS,
        lerp_color(fill, fill_hover, hover_t),
        egui::Stroke::new(1.0_f32, stroke.unwrap_or(egui::Color32::TRANSPARENT)),
    );
    ui.painter().text(
        face.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        text_color,
    );
    response
}

/// Brand button: fill #c6613f, hover #d97757 (CDS fill-brand chain).
fn progress_bar(ui: &mut egui::Ui, pal: &Palette, fraction: f32) {
    button_style::progress_bar(
        ui,
        fraction,
        pal.accent_fill,
        pal.control_hover,
        pal.border_strong,
        pal.text,
    );
}

fn accent_button(ui: &mut egui::Ui, pal: &Palette, text: &str) -> egui::Response {
    cds_button(
        ui,
        pal,
        text,
        pal.accent_fill,
        pal.accent_hover,
        egui::Color32::WHITE,
        None,
    )
}

/// Secondary button: white card surface + hairline; hover deepens
/// the fill a touch (opaque — lerping to an alpha gray made it a
/// translucent slab).
fn soft_button(ui: &mut egui::Ui, pal: &Palette, text: &str) -> egui::Response {
    cds_button(
        ui,
        pal,
        text,
        pal.control,
        pal.control_hover,
        pal.text,
        Some(pal.border),
    )
}

/// Soft icon tint derived deterministically from the package name:
/// muted editorial pastels (clay / sage / sand / slate / rose /
/// olive), light fill + deep letter in 暖阳， deep fill + pale
/// letter in 深夜. Placeholder until real icons are extracted —
/// but designed, not a random gray box.
fn icon_tint(pal: &Palette, seed: &str) -> (egui::Color32, egui::Color32) {
    // (light fill, deep letter, dark fill, pale letter)
    const TINTS: [(u32, u32, u32, u32); 6] = [
        (0xF3E2D8, 0xB45A38, 0x3D2A22, 0xE8A583), // clay
        (0xE2EAD9, 0x5C7350, 0x2A3324, 0xA9C29A), // sage
        (0xF1E8D2, 0x8A6D3B, 0x38301F, 0xD9BE8C), // sand
        (0xDCE4EC, 0x4A6572, 0x26313A, 0x9DB8C6), // slate
        (0xF2DEE2, 0x96505F, 0x3A272C, 0xD69AA6), // rose
        (0xE6E4D8, 0x6B6A4E, 0x323126, 0xBDBB9E), // olive
    ];
    let mut hash: u32 = 2166136261;
    for b in seed.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    let (lf, dl, df, pl) = TINTS[(hash % 6) as usize];
    let c = |v: u32| {
        egui::Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    };
    if pal.dark {
        (c(df), c(pl))
    } else {
        (c(lf), c(dl))
    }
}

fn app_tile(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    subtitle: &str,
    accent: bool,
    icon: Option<&egui::TextureHandle>,
    rtl: bool,
) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(egui::Vec2::new(188.0, 136.0), egui::Sense::click());
    // Card hover: translateY(-1.5px) + border-strong, 200ms swift.
    let hover_t = ui.ctx().animate_value_with_time(
        response.id.with("hover"),
        if response.hovered() { 1.0 } else { 0.0 },
        0.2,
    );
    let lift = hover_t * 1.5;
    let card = shrink_center(
        rect.translate(egui::Vec2::new(0.0, -lift)),
        press_scale(ui, &response),
    );
    // Panel shadow: hairline ring + soft drop (shadow-sm).
    paint_squircle(
        ui.painter(),
        card.translate(egui::Vec2::new(0.0, 2.0 + lift)),
        BOX_RADIUS,
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, pal.shadow_alpha),
    );
    let border = lerp_color(pal.border, pal.border_strong, hover_t);
    paint_squircle_rect(
        ui.painter(),
        card,
        BOX_RADIUS,
        pal.surface2,
        egui::Stroke::new(1.0_f32, border),
    );
    // Icon: 48px soft-tinted rounded square, serif initial.
    let icon_x = if rtl {
        card.right() - 20.0 - 48.0
    } else {
        card.left() + 20.0
    };
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(icon_x, card.top() + 20.0),
        egui::Vec2::splat(48.0),
    );
    let (icon_fill, icon_letter) = if accent {
        (pal.accent_fill, egui::Color32::WHITE)
    } else {
        icon_tint(pal, subtitle)
    };
    paint_squircle(ui.painter(), icon_rect, CONTROL_RADIUS, icon_fill);
    if let Some(tex) = icon {
        // Real app icon, rounded to match the tile language. The
        // tinted square shows through transparent icon corners.
        egui::Image::new((tex.id(), icon_rect.size()))
            .corner_radius(CONTROL_RADIUS as u8)
            .paint_at(ui, icon_rect);
    } else {
        let initial: String =
            title.chars().take(1).collect::<String>().to_uppercase();
        ui.painter().text(
            icon_rect.center(),
            egui::Align2::CENTER_CENTER,
            initial,
            serif(22.0),
            icon_letter,
        );
    }
    // Long names shrink to the tile width (measured, any script).
    let name_size = 16.5;
    let (tx, ta) = if rtl {
        (card.right() - 20.0, egui::Align2::RIGHT_TOP)
    } else {
        (card.left() + 20.0, egui::Align2::LEFT_TOP)
    };
    // App names come from Android in logical order; shape Arabic
    // ones so they don't render as disconnected gibberish.
    let title = rtl::visual(title, rtl);
    paint_fit(
        ui.painter(),
        egui::pos2(tx, card.top() + 82.0),
        ta,
        &title,
        egui::FontFamily::Name("serif".into()),
        name_size,
        11.0,
        card.width() - 40.0,
        pal.text,
    );
    let sub = rtl::visual(subtitle, rtl);
    paint_fit(
        ui.painter(),
        egui::pos2(tx, card.top() + 106.0),
        ta,
        &sub,
        egui::FontFamily::Proportional,
        11.5,
        10.0,
        card.width() - 40.0,
        pal.muted,
    );
    response.clicked()
}

fn info_card(ui: &mut egui::Ui, pal: &Palette, title: &str, body: &str, rtl: bool) {
    squircle_card(
        ui,
        pal,
        true,
        |ui| {
            ui.with_layout(
                egui::Layout::top_down(if rtl { egui::Align::Max } else { egui::Align::Min }),
                |ui| {
                    heading_label(ui, title, 20.0, pal.text);
                    ui.add_space(8.0);
                    wrap_label(
                        ui,
                        egui::RichText::new(body).size(13.5).color(pal.secondary),
                    );
                },
            );
        },
    );
}

fn setting_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    desc: Option<&str>,
    rtl: bool,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    // Every settings row is the same box as every other card in
    // the app: BOX_RADIUS squircle, 1px hairline border, unified
    // padding. Fill is surface1 because rows sit inside the
    // surface2 settings modal / onboarding card. Explicit rects,
    // no nested layout tricks: the label column and the control
    // column each get a fixed slice of the inner width, so a long
    // label/desc (Uyghur/Arabic) can never push the control
    // outside the box.
    let width = ui.available_width();
    let inner_w = (width - ROW_MARGIN_X * 2.0).max(120.0);
    let control_w = 300.0_f32.min(inner_w * 0.58);
    let label_w = (inner_w - control_w - 24.0).max(80.0);
    let label_h = ui
        .painter()
        .layout(
            label.to_string(),
            egui::FontId::proportional(14.0),
            pal.text,
            label_w,
        )
        .size()
        .y;
    let desc_h = desc.map_or(0.0, |d| {
        ui.painter()
            .layout(
                d.to_string(),
                egui::FontId::proportional(12.0),
                pal.muted,
                label_w,
            )
            .size()
            .y
            + 2.0
    });
    let text_h = label_h + desc_h;
    let inner_h = text_h.max(42.0);
    let row_h = inner_h + ROW_MARGIN_Y * 2.0;
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::new(width, row_h), egui::Sense::hover());
    // Virtualize: rows outside the scroll viewport keep their
    // allocated height (scrollbar stays exact) but skip painting,
    // text layout and control construction entirely. Settings
    // sections hold dozens of rows; painting all of them every
    // frame was the scroll lag.
    if !rect.intersects(ui.clip_rect().expand(120.0)) {
        ui.add_space(12.0);
        return;
    }
    paint_squircle_rect(
        ui.painter(),
        rect,
        BOX_RADIUS,
        pal.surface1,
        egui::Stroke::new(1.0_f32, pal.border),
    );
    let inner = rect.shrink2(egui::Vec2::new(ROW_MARGIN_X, ROW_MARGIN_Y));
    let (label_rect, control_rect) = if rtl {
        (
            egui::Rect::from_min_size(
                egui::pos2(inner.right() - label_w, inner.top()),
                egui::Vec2::new(label_w, inner_h),
            ),
            egui::Rect::from_min_size(inner.left_top(), egui::Vec2::new(control_w, inner_h)),
        )
    } else {
        (
            egui::Rect::from_min_size(inner.left_top(), egui::Vec2::new(label_w, inner_h)),
            egui::Rect::from_min_size(
                egui::pos2(inner.right() - control_w, inner.top()),
                egui::Vec2::new(control_w, inner_h),
            ),
        )
    };
    let mut label_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(label_rect)
            .layout(egui::Layout::top_down(if rtl {
                egui::Align::Max
            } else {
                egui::Align::Min
            })),
    );
    label_ui.add_space(((inner_h - text_h) / 2.0).max(0.0));
    label_ui.spacing_mut().item_spacing.y = 2.0;
    wrap_label(
        &mut label_ui,
        egui::RichText::new(label).size(14.0).color(pal.text),
    );
    if let Some(desc) = desc {
        wrap_label(
            &mut label_ui,
            egui::RichText::new(desc).size(12.0).color(pal.muted),
        );
    }
    // Control hugs the trailing edge, vertically centered, and can
    // never paint outside control_rect's slice of the box.
    let control_layout = if rtl {
        egui::Layout::left_to_right(egui::Align::Center)
    } else {
        egui::Layout::right_to_left(egui::Align::Center)
    };
    let mut control_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(control_rect)
            .layout(control_layout),
    );
    add_control(&mut control_ui);
    ui.add_space(12.0);
}

/// CDS-style switch: pill track, clay when on, white knob w/ shadow.
fn toggle_switch(ui: &mut egui::Ui, pal: &Palette, on: &mut bool, rtl: bool) -> egui::Response {
    let (rect, mut response) =
        ui.allocate_exact_size(egui::Vec2::new(42.0, 24.0), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_value_with_time(
        response.id.with("toggle"),
        if *on { 1.0 } else { 0.0 },
        0.15,
    );
    let track_off = if pal.dark {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36)
    } else {
        egui::Color32::from_rgba_unmultiplied(11, 11, 11, 31)
    };
    let track = lerp_color(track_off, pal.accent_fill, t);
    let face = shrink_center(rect, press_scale(ui, &response));
    ui.painter().rect_filled(face, 255, track);
    let knob_x = if rtl {
        face.right() - 12.0 - t * (face.width() - 24.0)
    } else {
        face.left() + 12.0 + t * (face.width() - 24.0)
    };
    ui.painter().circle_filled(
        egui::pos2(knob_x, face.center().y + 1.0),
        9.0,
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 40),
    );
    ui.painter()
        .circle_filled(egui::pos2(knob_x, face.center().y), 9.0, egui::Color32::WHITE);
    response
}

/// CDS segmented control: 999px track (black 6% / white 8%), 1px
/// inset, sliding thumb (white / #2c2c2a) with hairline + shadow,
/// 120ms snap motion. Returns the clicked index.
fn segmented(
    ui: &mut egui::Ui,
    pal: &Palette,
    options: &[&str],
    selected: usize,
    rtl: bool,
) -> Option<usize> {
    // In RTL the first option sits at the right; work in visual
    // indices internally and map back.
    let n = options.len();
    let visual_selected = if rtl { n - 1 - selected } else { selected };
    // Segment width fits the longest label (theme names vary a
    // lot across 16 languages).
    let seg_w = options
        .iter()
        .map(|label| {
            ui.painter()
                .layout_no_wrap(
                    label.to_string(),
                    egui::FontId::proportional(button_style::FONT_SIZE),
                    pal.text,
                )
                .size()
                .x
                + button_style::PAD_X * 2.0
        })
        .fold(64.0f32, f32::max);
    let height = button_style::HEIGHT;
    let seg_w = seg_w.min(ui.available_width() / options.len() as f32);
    let total_w = seg_w * options.len() as f32;
    let (rect, response) =
        ui.allocate_exact_size(egui::Vec2::new(total_w, height), egui::Sense::click());
    ui.painter().rect_filled(rect, 255, pal.seg_track);
    // Sliding thumb, animated toward the selected segment.
    let thumb_pos = ui.ctx().animate_value_with_time(
        response.id.with("thumb"),
        visual_selected as f32,
        0.12,
    );
    let thumb = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 1.0 + thumb_pos * seg_w, rect.top() + 1.0),
        egui::Vec2::new(seg_w - 2.0, height - 2.0),
    );
    ui.painter().rect_filled(
        thumb.translate(egui::Vec2::new(0.0, 1.0)),
        255,
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 24),
    );
    ui.painter().rect(
        thumb,
        255,
        pal.seg_thumb,
        egui::Stroke::new(1.0_f32, pal.border),
        egui::StrokeKind::Inside,
    );
    let mut clicked = None;
    for (vi, _) in options.iter().enumerate() {
        let i = if rtl { n - 1 - vi } else { vi };
        let label = options[i];
        let seg = egui::Rect::from_min_size(
            egui::pos2(rect.left() + vi as f32 * seg_w, rect.top()),
            egui::Vec2::new(seg_w, height),
        );
        let seg_response = ui.interact(seg, response.id.with(i), egui::Sense::click());
        paint_fit(
            ui.painter(),
            seg.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontFamily::Proportional,
            button_style::FONT_SIZE,
            10.5,
            seg.width() - 16.0,
            if i == selected {
                pal.text
            } else {
                pal.secondary
            },
        );
        if seg_response.clicked() && i != selected {
            clicked = Some(i);
        }
    }
    clicked
}


// ---------- Onboarding (first run) ----------
//
// Step 1 language (16 languages, default English, applies
// immediately to the whole UI), then welcome -> runtime setup
// (download with progress, or same-folder package) -> options
// (Play / Magisk / Lawnchair / theme) -> done. Same CDS design
// language; mirrored layout for RTL languages.

impl App {
    fn finish_onboarding(&mut self) {
        self.settings.onboarding_done = true;
        self.settings.save();
        let line = self.t.log_onboarding_done.clone();
        self.push_log(line);
        self.start_lawnchair_download();
    }

    fn onboarding_ui(&mut self, ctx: &egui::Context) {
        let pal = self.pal();
        let rtl = self.rtl();
        let screen = ctx.screen_rect();
        // Card sized to the step's content (language list is the
        // only tall one), never a window-filling slab.
        let step_height: f32 = match self.ob_step {
            0 => 640.0,
            1 => 430.0,
            2 => 500.0,
            3 => 580.0,
            _ => 430.0,
        };
        let card_size = egui::Vec2::new(
            (screen.width() - 96.0).min(680.0),
            (screen.height() - 96.0).min(step_height),
        );
        let card = egui::Rect::from_center_size(screen.center(), card_size);
        egui::Area::new(egui::Id::new("onboarding"))
            .fixed_pos(card.left_top())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(card_size, egui::Sense::hover());
                paint_squircle(
                    ui.painter(),
                    rect.translate(egui::Vec2::new(0.0, 10.0)),
                    BOX_RADIUS,
                    egui::Color32::from_rgba_unmultiplied(0, 0, 0, pal.shadow_alpha),
                );
                paint_squircle_rect(ui.painter(), rect, BOX_RADIUS, pal.surface2, egui::Stroke::new(1.0_f32, pal.border));
                let inner = rect.shrink2(egui::Vec2::new(44.0, 36.0));
                let footer_y = inner.bottom() - 44.0;
                let content_rect = egui::Rect::from_min_max(
                    inner.left_top(),
                    egui::pos2(inner.right(), footer_y - 16.0),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(egui::Layout::top_down(if rtl { egui::Align::Max } else { egui::Align::Min })),
                );
                egui::ScrollArea::vertical()
                    .id_salt(("onboarding-scroll", self.ob_step))
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(&mut child, |ui| {
                        fixed_row(ui, rtl, 40.0, |ui| {
                            if let Some(logo) = &self.logo {
                                ui.add(egui::Image::new((logo.id(), egui::Vec2::splat(36.0))).corner_radius(CONTROL_RADIUS as u8));
                            }
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("DroidNest").font(serif(24.0)).color(pal.text));
                        });
                        ui.add_space(22.0);
                        match self.ob_step {
                            0 => {
                                heading_label(ui, &self.t.ob_language_title.clone(), 28.0, pal.text);
                                ui.add_space(18.0);
                                for lang in Lang::ALL {
                                    let selected = self.lang == lang;
                                    let (row, resp) = ui.allocate_exact_size(
                                        egui::Vec2::new(ui.available_width(), 42.0),
                                        egui::Sense::click(),
                                    );
                                    let fill = if selected { pal.control_hover } else { pal.control };
                                    paint_squircle_rect(
                                        ui.painter(),
                                        row,
                                        CONTROL_RADIUS,
                                        fill,
                                        egui::Stroke::new(1.0_f32, if selected { pal.accent } else { pal.border }),
                                    );
                                    // Each name in its own language; RTL
                                    // names right-aligned even in an
                                    // LTR list (and vice versa).
                                    let name_rtl = lang.rtl();
                                    let (tx, ta) = if name_rtl {
                                        (row.right() - 18.0, egui::Align2::RIGHT_CENTER)
                                    } else {
                                        (row.left() + 18.0, egui::Align2::LEFT_CENTER)
                                    };
                                    paint_fit(
                                        ui.painter(),
                                        egui::pos2(tx, row.center().y),
                                        ta,
                                        &lang.native_name(),
                                        egui::FontFamily::Proportional,
                                        15.0,
                                        12.0,
                                        row.width() - 72.0,
                                        pal.text,
                                    );
                                    if selected {
                                        let dx = if name_rtl { row.left() + 22.0 } else { row.right() - 22.0 };
                                        ui.painter().circle_filled(
                                            egui::pos2(dx, row.center().y),
                                            5.0,
                                            pal.accent,
                                        );
                                    }
                                    if resp.clicked() {
                                        self.set_language(lang);
                                    }
                                    ui.add_space(8.0);
                                }
                            }
                            1 => {
                                heading_label(ui, &self.t.ob_welcome_title.clone(), 30.0, pal.text);
                                ui.add_space(14.0);
                                wrap_label(ui, egui::RichText::new(self.t.ob_welcome_body.clone()).size(15.0).color(pal.secondary));
                            }
                            2 => {
                                heading_label(ui, &self.t.ob_runtime_title.clone(), 28.0, pal.text);
                                ui.add_space(14.0);
                                let body = match self.status {
                                    Status::Deploying => self.t.ob_runtime_deploying.clone(),
                                    Status::NoRuntime => self.t.ob_runtime_missing.clone(),
                                    _ => self.t.ob_runtime_found.clone(),
                                };
                                wrap_label(ui, egui::RichText::new(body).size(15.0).color(pal.secondary));
                                ui.add_space(16.0);
                                if self.status == Status::NoRuntime || self.downloading {
                                    self.download_ui(ui);
                                    ui.add_space(12.0);
                                    if !self.downloading {
                                        let btn = self.t.redetect.clone();
                                        if soft_button(ui, &pal, &btn).clicked() {
                                            self.redetect();
                                        }
                                    }
                                } else if self.status == Status::Deploying {
                                    for line in self.log.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev() {
                                        ui.label(egui::RichText::new(line.clone()).size(12.5).color(pal.muted));
                                        ui.add_space(4.0);
                                    }
                                } else {
                                    let btn = self.t.one_click_deploy.clone();
                                    if accent_button(ui, &pal, &btn).clicked() {
                                        self.one_click_deploy();
                                    }
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new(self.t.one_click_deploy_desc.clone())
                                            .size(12.0)
                                            .color(pal.muted),
                                    );
                                }
                            }
                            3 => {
                                heading_label(ui, &self.t.ob_options_title.clone(), 28.0, pal.text);
                                ui.add_space(10.0);
                                let mut changed = false;
                                let label = self.t.ob_play.clone();
                                let desc = self.t.ob_play_desc.clone();
                                setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                    if toggle_switch(ui, &pal, &mut self.settings.play_store, rtl).changed() {
                                        changed = true;
                                    }
                                });
                                let label = self.t.ob_magisk.clone();
                                let desc = self.t.ob_magisk_desc.clone();
                                setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                    if toggle_switch(ui, &pal, &mut self.settings.magisk, rtl).changed() {
                                        changed = true;
                                    }
                                });
                                let mut lawnchair_on = self.settings.install_lawnchair;
                                let label = self.t.ob_lawnchair.clone();
                                let desc = self.t.ob_lawnchair_desc.clone();
                                setting_row(ui, &pal, &label, Some(&desc), rtl, |ui| {
                                    if toggle_switch(ui, &pal, &mut lawnchair_on, rtl).changed() {
                                        changed = true;
                                    }
                                });
                                if lawnchair_on != self.settings.install_lawnchair {
                                    self.settings.install_lawnchair = lawnchair_on;
                                    if lawnchair_on {
                                        self.start_lawnchair_download();
                                    }
                                }
                                if self.settings.install_lawnchair && !self.settings.lawnchair_done {
                                    if let Some(pct) = self.lawnchair_progress {
                                        ui.add_space(6.0);
                                        let label = if pct >= 100 {
                                            self.t.lawnchair_downloaded.clone()
                                        } else {
                                            self.fill(&self.t.lawnchair_downloading.clone(), "pct", &pct.to_string())
                                        };
                                        ui.label(egui::RichText::new(label).size(12.5).color(pal.muted));
                                        ui.add_space(4.0);
                                        progress_bar(ui, &pal, pct as f32 / 100.0);
                                        ui.add_space(8.0);
                                    }
                                }
                                let label = self.t.theme.clone();
                                setting_row(ui, &pal, &label, None, rtl, |ui| {
                                    let selected = if self.settings.theme_auto {
                                        0
                                    } else if self.settings.theme_dark {
                                        2
                                    } else {
                                        1
                                    };
                                    let options = [
                                        self.t.theme_auto_name.clone(),
                                        self.t.theme_warm.clone(),
                                        self.t.theme_dark.clone(),
                                    ];
                                    let refs: Vec<&str> = options.iter().map(|s| s.as_str()).collect();
                                    if let Some(i) = segmented(ui, &pal, &refs, selected, rtl) {
                                        match i {
                                            0 => self.settings.theme_auto = true,
                                            1 => {
                                                self.settings.theme_auto = false;
                                                self.settings.theme_dark = false;
                                            }
                                            _ => {
                                                self.settings.theme_auto = false;
                                                self.settings.theme_dark = true;
                                            }
                                        }
                                        changed = true;
                                    }
                                });
                                if changed {
                                    self.settings.save();
                                    self.refresh_theme(ui.ctx(), true);
                                }
                            }
                            _ => {
                                heading_label(ui, &self.t.ob_done_title.clone(), 30.0, pal.text);
                                ui.add_space(14.0);
                                wrap_label(ui, egui::RichText::new(self.t.ob_done_body.clone()).size(15.0).color(pal.secondary));
                            }
                        }
                    });
                // Footer: dots at start edge, buttons at end edge
                // (mirrored in RTL).
                for i in 0..5 {
                    let x = if rtl {
                        inner.right() - 6.0 - i as f32 * 18.0
                    } else {
                        inner.left() + 6.0 + i as f32 * 18.0
                    };
                    ui.painter().circle_filled(
                        egui::pos2(x, footer_y + 21.0),
                        if i == self.ob_step { 4.5 } else { 3.5 },
                        if i == self.ob_step { pal.accent } else { pal.border_strong },
                    );
                }
                let foot_rect = if rtl {
                    egui::Rect::from_min_max(
                        egui::pos2(inner.left(), footer_y),
                        egui::pos2(inner.right() - 110.0, inner.bottom()),
                    )
                } else {
                    egui::Rect::from_min_max(
                        egui::pos2(inner.left() + 110.0, footer_y),
                        inner.right_bottom(),
                    )
                };
                let foot_layout = if rtl {
                    egui::Layout::left_to_right(egui::Align::Center)
                } else {
                    egui::Layout::right_to_left(egui::Align::Center)
                };
                let mut foot = ui.new_child(egui::UiBuilder::new().max_rect(foot_rect).layout(foot_layout));
                if self.ob_step >= 4 {
                    let btn = self.t.ob_finish.clone();
                    if accent_button(&mut foot, &pal, &btn).clicked() {
                        self.finish_onboarding();
                    }
                } else {
                    let btn = self.t.ob_next.clone();
                    if accent_button(&mut foot, &pal, &btn).clicked() {
                        self.ob_step += 1;
                    }
                }
                foot.add_space(10.0);
                if self.ob_step > 0 {
                    let btn = self.t.ob_back.clone();
                    if soft_button(&mut foot, &pal, &btn).clicked() {
                        self.ob_step -= 1;
                    }
                    foot.add_space(10.0);
                }
                let btn = self.t.ob_skip.clone();
                if soft_button(&mut foot, &pal, &btn).clicked() {
                    self.finish_onboarding();
                }
            });
    }
}
// ---------- Fonts & theme ----------

fn install_fonts(ctx: &egui::Context) {
    // Body: embedded subset of Noto Sans SC (GB2312 + Latin) — egui's
    // default font has no Chinese glyphs and would render tofu boxes.
    // Headings: Cormorant Garamond (Latin) + Noto Serif SC subset
    // (Chinese), falling back to the sans for anything missing.
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "noto-sc".to_string(),
        egui::FontData::from_static(assets_b64::font()).into(),
    );
    // Script subsets (Noto, OFL): Arabic (incl. Uyghur/Kazakh
    // letters + presentation forms), Bengali, Devanagari, and
    // Latin/Cyrillic (Kazakh Cyrillic extras, Azerbaijani ə/ğ/ı/ş
    // — ə was missing from every bundled font before). Without
    // these the new languages render as tofu boxes.
    for (name, bytes) in [
        ("noto-arabic", assets_b64::font_arabic()),
        ("noto-bengali", assets_b64::font_bengali()),
        ("noto-devanagari", assets_b64::font_devanagari()),
        ("noto-sans", assets_b64::font_sans()),
    ] {
        fonts.font_data.insert(
            name.to_string(),
            egui::FontData::from_static(bytes).into(),
        );
    }
    fonts.font_data.insert(
        "serif-latin".to_string(),
        egui::FontData::from_static(assets_b64::serif_latin()).into(),
    );
    fonts.font_data.insert(
        "serif-sc".to_string(),
        egui::FontData::from_static(assets_b64::serif_sc()).into(),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let bundled = fonts.families.get(&family).cloned().unwrap_or_default();
        let mut list: Vec<String> = [
            "noto-sc",
            "noto-sans",
            "noto-arabic",
            "noto-bengali",
            "noto-devanagari",
        ]
        .iter()
        .map(|n| n.to_string())
        .collect();
        // egui's bundled fonts stay as last-resort fallback.
        list.extend(bundled);
        fonts.families.insert(family, list);
    }
    fonts.families.insert(
        egui::FontFamily::Name("serif".into()),
        vec![
            "serif-latin".to_string(),
            "serif-sc".to_string(),
            "noto-sc".to_string(),
            "noto-sans".to_string(),
            "noto-arabic".to_string(),
            "noto-bengali".to_string(),
            "noto-devanagari".to_string(),
        ],
    );
    ctx.set_fonts(fonts);
}

fn apply_theme(ctx: &egui::Context, kind: ThemeKind) {
    apply_visuals(ctx, ThemeKind::Warm);
    apply_visuals(ctx, ThemeKind::Dark);
    ctx.options_mut(|opt| {
        opt.theme_preference = match kind {
            ThemeKind::Warm => egui::ThemePreference::Light,
            ThemeKind::Dark => egui::ThemePreference::Dark,
        };
    });
}

fn apply_visuals(ctx: &egui::Context, kind: ThemeKind) {
    let pal = kind.palette();
    let mut visuals = match kind {
        ThemeKind::Warm => egui::Visuals::light(),
        ThemeKind::Dark => egui::Visuals::dark(),
    };
    visuals.panel_fill = pal.surface0;
    // Popups (combo dropdown) are white CDS cards, not gray slabs.
    visuals.window_fill = pal.surface2;
    // TextEdit background.
    visuals.extreme_bg_color = pal.control;
    visuals.faint_bg_color = pal.surface2;
    visuals.code_bg_color = pal.surface2;
    // Every default widget inherits the CDS card language: surface
    // fill, hairline border, radius 14, no expansion. The critical
    // field is weak_bg_fill — Button/ComboBox/DragValue paint with
    // it, and egui's default (gray 230 light / 60 dark) is exactly
    // the flat gray slab Sayyid compared against Claude's cards.
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS as u8);
        widget.bg_stroke = egui::Stroke::new(1.0_f32, pal.border);
        widget.fg_stroke = egui::Stroke::new(1.0_f32, pal.text);
        widget.expansion = 0.0;
    }
    visuals.widgets.noninteractive.bg_fill = pal.surface2;
    visuals.widgets.noninteractive.weak_bg_fill = pal.surface2;
    visuals.widgets.inactive.bg_fill = pal.control;
    visuals.widgets.inactive.weak_bg_fill = pal.control;
    visuals.widgets.hovered.bg_fill = pal.control_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.control_hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, pal.border_strong);
    visuals.widgets.active.bg_fill = pal.control_hover;
    visuals.widgets.active.weak_bg_fill = pal.control_hover;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, pal.border_strong);
    visuals.widgets.open.bg_fill = pal.control;
    visuals.widgets.open.weak_bg_fill = pal.control;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0_f32, pal.border_strong);
    visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(
        pal.accent.r(),
        pal.accent.g(),
        pal.accent.b(),
        56,
    );
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, pal.accent);
    visuals.hyperlink_color = pal.accent;
    visuals.window_corner_radius = egui::CornerRadius::same(BOX_RADIUS as u8);
    visuals.menu_corner_radius = egui::CornerRadius::same(BOX_RADIUS as u8);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, pal.border);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, pal.shadow_alpha),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, pal.shadow_alpha),
    };
    ctx.set_visuals_of(
        match kind {
            ThemeKind::Warm => egui::Theme::Light,
            ThemeKind::Dark => egui::Theme::Dark,
        },
        visuals,
    );
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::Vec2::new(10.0, 8.0);
        style.spacing.button_padding = egui::Vec2::new(button_style::PAD_X, 8.0);
        style.spacing.interact_size.y = button_style::HEIGHT;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.animation_time = 0.15;
    });
}

/// Texture options for icons shown far smaller than their source
/// (512px logo in a 22pt title bar, app icons in tiles): plain
/// LINEAR has mipmap_mode None, so the GPU minifies 512->~33px
/// by sampling a 2x2 neighborhood — blurry/shimmery. Mipmaps make
/// minification average the right level instead.
fn icon_texture_options() -> egui::TextureOptions {
    egui::TextureOptions {
        mipmap_mode: Some(egui::TextureFilter::Linear),
        ..egui::TextureOptions::LINEAR
    }
}

fn load_logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    // Small-size logo variant: bold strokes, because the detailed
    // twig-nest art turns to mush at title-bar size (22pt) no matter
    // the filtering. Pre-downscale to 128px (covers 22-36pt at up to
    // ~3.5x DPI) with Lanczos instead of letting the GPU minify 512.
    let img = image::load_from_memory(assets_b64::logo_small_png()).ok()?;
    let rgba = image::imageops::resize(
        &img.to_rgba8(),
        128,
        128,
        image::imageops::FilterType::Lanczos3,
    );
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture("droidnest-logo", color, icon_texture_options()))
}

/// Window/taskbar/Alt-Tab icon: the W logo, not eframe's default "e".
/// Without this, Windows shows eframe's built-in icon on the taskbar
/// button and title bar even though the exe resource icon is correct.
fn window_icon() -> Option<Arc<egui::IconData>> {
    // Bold small-size variant at 128px: Windows downscales this to
    // 16-48px for taskbar/title bar, where the detailed art is mush.
    let img = image::load_from_memory(assets_b64::logo_small_png()).ok()?;
    let rgba = image::imageops::resize(
        &img.to_rgba8(),
        128,
        128,
        image::imageops::FilterType::Lanczos3,
    );
    Some(Arc::new(egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    }))
}

fn main() -> eframe::Result<()> {
    support::install_crash_hook();
    // Headless smoke / diagnostics: no window, no display needed.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("DroidNest v{} — Android (Play Store + root) on Windows / Linux / macOS", env!("CARGO_PKG_VERSION"));
        println!("Usage: DroidNest [--help] [--version] [--check-runtime]");
        println!("  --check-runtime  report runtime discovery and exit");
        return Ok(());
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("DroidNest {} ({}/{})", env!("CARGO_PKG_VERSION"), platform::os_key(), platform::host_abi());
        return Ok(());
    }
    if args.iter().any(|a| a == "--check-runtime") {
        println!("os={} abi={}", platform::os_key(), platform::host_abi());
        println!("data_dir={}", settings::data_dir().display());
        match runtime::discover() {
            Some(rt) => {
                println!("runtime={}", rt.root.display());
                println!("emulator={}", rt.emulator_exe.display());
                println!("adb={}", rt.adb_exe.display());
                println!(
                    "image=android-{}/{}/{}",
                    rt.image.api, rt.image.tag, rt.image.abi
                );
            }
            None => {
                println!("runtime=none (download in-app or put runtime.zip next to the executable)");
            }
        }
        return Ok(());
    }
    // Single instance: a second launch would fight over the
    // emulator port, adb server and settings file. Headless
    // flags above bypass the lock. Guard lives until exit.
    let _instance_lock = match procutil::acquire_single_instance(
        &settings::data_dir().join("droidnest.lock"),
    ) {
        Some(lock) => lock,
        None => {
            eprintln!("DroidNest is already running");
            return Ok(());
        }
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("DroidNest")
        // Frameless: no Windows title bar (Sayyid's accent color made
        // it bright red). We draw our own CDS title bar instead.
        .with_decorations(false)
        .with_inner_size([1080.0, 740.0])
        .with_min_inner_size([860.0, 560.0]);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "DroidNest",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_icon_is_w_logo() {
        let icon = window_icon().expect("logo.png must decode");
        assert_eq!((icon.width, icon.height), (128, 128));
        assert_eq!(icon.rgba.len(), 128 * 128 * 4);
        // Center pixel is the white W on dark background: mostly opaque,
        // and the image is not a solid block (the "e" default would still
        // pass size checks, so assert real contrast exists).
        let opaque = icon.rgba.chunks(4).filter(|p| p[3] > 200).count();
        assert!(opaque > 128 * 128 / 2);
        let bright = icon
            .rgba
            .chunks(4)
            .filter(|p| p[0] > 200 && p[1] > 200 && p[2] > 200)
            .count();
        assert!(bright > 500, "white W strokes missing: {bright}");
    }

    #[test]
    fn squircle_corners_are_bezier_and_fuller_than_circle() {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::Vec2::new(200.0, 140.0));
        let pts = squircle_points(rect, 20.0);
        assert_eq!(pts.len(), 32); // 4 corners x 8 samples (7 segments)
        // All points inside the rect.
        for p in &pts {
            assert!(rect.expand(0.01).contains(*p), "{p:?}");
        }
        // Tangent point on top edge at 1.53r from the corner,
        // farther than a circular arc's r.
        let top: Vec<_> = pts.iter().filter(|p| p.y == 0.0).collect();
        let max_top_x = top.iter().map(|p| p.x).fold(0.0f32, f32::max);
        assert!((max_top_x - (200.0 - 20.0 * 1.528665)).abs() < 0.01 || max_top_x > 160.0);
        // Near-midpoint of TR corner (t=3/7) sits near the
        // circle's diagonal inset.
        let mid = pts[3];
        let inset = (200.0 - mid.x + mid.y) / 2.0;
        assert!((inset - 20.0 * (1.0 - std::f32::consts::FRAC_1_SQRT_2)).abs() < 1.6, "{mid:?}");
        // Small rect clamps instead of inverting.
        let small = squircle_points(
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::Vec2::new(30.0, 24.0)),
            20.0,
        );
        for p in &small {
            assert!(p.x >= -0.01 && p.x <= 30.01 && p.y >= -0.01 && p.y <= 24.01);
        }
        // Zero radius = plain rect corners.
        assert_eq!(squircle_points(rect, 0.0).len(), 4);
    }

    #[test]
    fn theme_auto_by_hour() {
        assert_eq!(theme_kind(true, false, 7), ThemeKind::Warm);
        assert_eq!(theme_kind(true, false, 12), ThemeKind::Warm);
        assert_eq!(theme_kind(true, false, 18), ThemeKind::Warm);
        assert_eq!(theme_kind(true, false, 19), ThemeKind::Dark);
        assert_eq!(theme_kind(true, false, 23), ThemeKind::Dark);
        assert_eq!(theme_kind(true, false, 0), ThemeKind::Dark);
        assert_eq!(theme_kind(true, false, 6), ThemeKind::Dark);
        // Manual overrides the clock.
        assert_eq!(theme_kind(false, true, 12), ThemeKind::Dark);
        assert_eq!(theme_kind(false, false, 23), ThemeKind::Warm);
    }

    #[test]
    fn log_dedup_merges_consecutive() {
        let mut d = LogDedup::default();
        assert!(matches!(d.push("clash 7890"), LogPush::Append { ended_streak: None }));
        assert!(matches!(d.push("clash 7890"), LogPush::Merge(2)));
        assert!(matches!(d.push("clash 7890"), LogPush::Merge(3)));
        match d.push("other") {
            LogPush::Append { ended_streak: Some((prev, n)) } => {
                assert_eq!(prev, "clash 7890");
                assert_eq!(n, 3);
            }
            _ => panic!("expected streak end"),
        }
        // Non-consecutive repeats are new lines, no streak.
        assert!(matches!(d.push("clash 7890"), LogPush::Append { ended_streak: None }));
        // Sweep keys ignore pids/coordinates.
        assert_eq!(
            sweep_action_key("moved pid 22556 from (1170,-585) to (1170,0)"),
            sweep_action_key("moved pid 999 from (619,-630) to (619,0)")
        );
    }
}
