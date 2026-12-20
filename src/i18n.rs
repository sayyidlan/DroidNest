//! Full UI localization: 16 languages, RTL included.
//!
//! Every user-visible string in the main UI, settings, onboarding
//! and manual comes from `Strings` / `manual()` here — no hardcoded
//! Chinese left in the UI layer. RTL languages (Arabic, Uyghur,
//! Kazakh-Arabic) are pre-shaped + bidi-reordered via `crate::rtl`
//! at construction time, because egui itself cannot shape
//! Arabic-script text.

use crate::rtl;

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Lang {
    En,
    Zh,
    De,
    Es,
    Fr,
    Pt,
    Ru,
    It,
    Ug,
    Bn,
    Hi,
    Ms,
    Kk,
    KkArab,
    Ar,
    Az,
}

impl Lang {
    pub fn from_code(code: &str) -> Lang {
        match code {
            "zh" => Lang::Zh,
            "de" => Lang::De,
            "es" => Lang::Es,
            "fr" => Lang::Fr,
            "pt" => Lang::Pt,
            "ru" => Lang::Ru,
            "it" => Lang::It,
            "ug" => Lang::Ug,
            "bn" => Lang::Bn,
            "hi" => Lang::Hi,
            "ms" => Lang::Ms,
            "kk" => Lang::Kk,
            "kk-arab" => Lang::KkArab,
            "ar" => Lang::Ar,
            "az" => Lang::Az,
            _ => Lang::En,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Zh => "zh",
            Lang::De => "de",
            Lang::Es => "es",
            Lang::Fr => "fr",
            Lang::Pt => "pt",
            Lang::Ru => "ru",
            Lang::It => "it",
            Lang::Ug => "ug",
            Lang::Bn => "bn",
            Lang::Hi => "hi",
            Lang::Ms => "ms",
            Lang::Kk => "kk",
            Lang::KkArab => "kk-arab",
            Lang::Ar => "ar",
            Lang::Az => "az",
        }
    }

    pub fn rtl(&self) -> bool {
        matches!(self, Lang::Ug | Lang::KkArab | Lang::Ar)
    }

    /// Native name shown in the language picker (always in its own
    /// language, shaped for display).
    pub fn native_name(&self) -> String {
        let raw = match self {
            Lang::En => "English",
            Lang::Zh => "中文",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
            Lang::Fr => "Français",
            Lang::Pt => "Português",
            Lang::Ru => "Русский",
            Lang::It => "Italiano",
            Lang::Ug => "ئۇيغۇرچە",
            Lang::Bn => "বাংলা",
            Lang::Hi => "हिन्दी",
            Lang::Ms => "Bahasa Melayu",
            Lang::Kk => "Қазақша",
            Lang::KkArab => "قازاقشا",
            Lang::Ar => "العربية",
            Lang::Az => "Azərbaycan dili",
        };
        rtl::visual(raw, self.rtl())
    }

    pub const ALL: [Lang; 16] = [
        Lang::En,
        Lang::Zh,
        Lang::De,
        Lang::Es,
        Lang::Fr,
        Lang::Pt,
        Lang::Ru,
        Lang::It,
        Lang::Ug,
        Lang::Bn,
        Lang::Hi,
        Lang::Ms,
        Lang::Kk,
        Lang::KkArab,
        Lang::Ar,
        Lang::Az,
    ];
}

/// All UI strings. Raw tables are &'static str in logical order;
/// `Strings::new` returns owned, display-ready (shaped) copies.
macro_rules! strings_struct {
    ($($field:ident),* $(,)?) => {
        pub struct Strings {
            $(pub $field: String,)*
        }
        struct RawStrings {
            $($field: &'static str,)*
        }
        impl Strings {
            fn from_raw(raw: RawStrings, rtl: bool) -> Strings {
                Strings {
                    $($field: rtl::visual(raw.$field, rtl),)*
                }
            }
        }
    };
}

strings_struct! {
    nav_apps, nav_install, nav_settings, nav_manual,
    status_need_deploy, status_deploying, status_stopped,
    status_starting, status_ready, status_stopping,
    hint_no_runtime, hint_deploying, hint_stopped, hint_starting,
    hint_ready, hint_stopping,
    start_android, stop, redetect, search_apps, refresh_apps,
    no_runtime_title, no_runtime_body,
    deploying_title, deploying_body,
    desktop_fallback, home_screen_sub,
    no_apps_ready, no_apps_stopped, cached_apps_hint,
    drop_title, drop_sub, choose_apk, install_tip, drop_overlay,
    search_settings, sec_runtime, sec_performance, sec_display, sec_lab,
    runtime_status, runtime_location, runtime_not_found,
    runtime_path_desc, runtime_choose_folder, runtime_path_invalid,
    emu_minimized, emu_minimized_desc,
    gpu_render, gpu_desc, memory, memory_desc, cores, cores_suffix,
    resolution, resolution_desc, max_font, max_font_desc,
    theme_auto, theme_auto_desc, theme, theme_desc_auto, theme_desc_manual,
    theme_warm, theme_dark, theme_auto_name,
    rerun_onboarding, rerun_desc, rerun_btn, lab_body,
    language, language_desc,
    runtime_url, runtime_url_desc,
    download_runtime, download_runtime_desc,
    one_click_deploy, one_click_deploy_desc,
    log_show, log_hide,
    ob_welcome_title, ob_welcome_body, ob_runtime_title,
    ob_runtime_found, ob_runtime_deploying, ob_runtime_missing,
    ob_options_title, ob_play, ob_play_desc, ob_magisk, ob_magisk_desc,
    ob_lawnchair, ob_lawnchair_desc, ob_done_title, ob_done_body,
    ob_back, ob_next, ob_skip, ob_finish, ob_language_title,
    lawnchair_downloading, lawnchair_downloaded,
    dl_downloading, dl_verifying, dl_failed, dl_retry, dl_size,
    dl_done_deploying,
    log_runtime_ready, log_deploy_failed, log_stopped, log_apps_count,
    log_home_app, log_install_ok, log_install_failed, log_started_app,
    log_opened_desktop, log_onboarding_done, log_lawnchair_ready,
    log_lawnchair_failed, log_dropped_apk, log_cleaning,
    log_no_runtime, log_found_runtime, log_still_no_runtime,
    log_deploying_start, log_read_apps_failed,
}

mod android_version;
mod az;
mod app_names;
mod data_a;
mod data_b;
mod data_c;
pub mod keymap;
pub mod lab;
mod lab_a;
mod lab_b;
mod lab_c;
pub mod log;
mod log_a;
mod log_b;
mod log_c;

pub use android_version::{
    android_version_log, android_version_strings, AndroidVersionStrings,
};
pub use app_names::{known_app_label, locale_candidates};
pub use keymap::{keymap_strings, KeymapStrings};
#[cfg_attr(not(windows), allow(unused_imports))] // capture log: Windows-only
pub use keymap::keymap_log;
pub use lab::{lab_log, lab_strings, LabStrings};
pub use log::{fill as log_fill, log as log_strings, set_current as set_log_language};

pub fn strings(lang: Lang) -> Strings {
    let raw = match lang {
        Lang::En => en(),
        Lang::Zh => zh(),
        Lang::De => data_a::de(),
        Lang::Es => data_a::es(),
        Lang::Fr => data_a::fr(),
        Lang::Pt => data_a::pt(),
        Lang::It => data_a::it(),
        Lang::Ru => data_b::ru(),
        Lang::Ms => data_b::ms(),
        Lang::Kk => data_b::kk(),
        Lang::Hi => data_b::hi(),
        Lang::Bn => data_b::bn(),
        Lang::Ar => data_c::ar(),
        Lang::Ug => data_c::ug(),
        Lang::KkArab => data_c::kk_arab(),
        Lang::Az => az::az(),
    };
    Strings::from_raw(raw, lang.rtl())
}

/// Manual sections (title, body), display-ready.
pub fn manual(lang: Lang) -> Vec<(String, String)> {
    let raw: &[(&str, &str)] = match lang {
        Lang::En => manual_en::MANUAL,
        Lang::Zh => manual_zh::MANUAL,
        Lang::De => data_a::MANUAL_DE,
        Lang::Es => data_a::MANUAL_ES,
        Lang::Fr => data_a::MANUAL_FR,
        Lang::Pt => data_a::MANUAL_PT,
        Lang::It => data_a::MANUAL_IT,
        Lang::Ru => data_b::MANUAL_RU,
        Lang::Ms => data_b::MANUAL_MS,
        Lang::Kk => data_b::MANUAL_KK,
        Lang::Hi => data_b::MANUAL_HI,
        Lang::Bn => data_b::MANUAL_BN,
        Lang::Ar => data_c::MANUAL_AR,
        Lang::Ug => data_c::MANUAL_UG,
        Lang::KkArab => data_c::MANUAL_KK_ARAB,
        Lang::Az => az::MANUAL_AZ,
    };
    raw.iter()
        .map(|(t, b)| (rtl::visual(t, lang.rtl()), rtl::visual(b, lang.rtl())))
        .collect()
}

mod manual_en;
mod manual_zh;

fn en() -> RawStrings {
    RawStrings {
        nav_apps: "Apps",
        nav_install: "Install APK",
        nav_settings: "Settings",
        nav_manual: "Manual",
        status_need_deploy: "Setup needed",
        status_deploying: "Setting up runtime…",
        status_stopped: "Not started",
        status_starting: "Starting…",
        status_ready: "Runtime ready",
        status_stopping: "Stopping…",
        hint_no_runtime: "No runtime found — download it, or put runtime.zip next to DroidNest",
        hint_deploying: "Setting up the runtime, first time takes a few minutes",
        hint_stopped: "Runtime not started — press Start Android, or open any app to boot",
        hint_starting: "Android is starting, one moment…",
        hint_ready: "Runtime ready — click an app to open it, or drop an APK to install",
        hint_stopping: "Stopping and cleaning up processes…",
        start_android: "Start Android",
        stop: "Stop",
        redetect: "Check again",
        search_apps: "Search apps",
        refresh_apps: "Refresh apps",
        no_runtime_title: "No runtime yet",
        no_runtime_body: "DroidNest needs the Android runtime package (about 1.35 GB). Download it here — resumable and verified — or put runtime.zip / the runtime folder next to DroidNest and press Check again.",
        deploying_title: "Setting up the runtime",
        deploying_body: "Unpacking and expanding the system image. The first time takes a few minutes; it becomes ready on its own, no restart needed.",
        desktop_fallback: "Home",
        home_screen_sub: "Android home screen",
        no_apps_ready: "No app list yet — press Refresh apps",
        no_apps_stopped: "Installed apps will show here after Android starts",
        cached_apps_hint: "Cached apps — tap one to start Android and open it",
        drop_title: "Drop an APK anywhere in the window",
        drop_sub: "Release to install. Android boots automatically if needed",
        choose_apk: "Choose APK file",
        install_tip: "Tip: 32-bit ARM apps (old WeChat builds) crash on the 64-bit image — install the 64-bit APK. Results and failure reasons appear in the log.",
        drop_overlay: "Release to install the APK",
        search_settings: "Search settings",
        sec_runtime: "Runtime & environment",
        sec_performance: "Performance & resources",
        sec_display: "Display",
        sec_lab: "Lab",
        runtime_status: "Runtime status",
        runtime_location: "Runtime location",
        runtime_not_found: "Not found (download it, or put runtime.zip next to the exe)",
        runtime_path_desc: "Choose the runtime folder manually; it is remembered and used first next time",
        runtime_choose_folder: "Choose folder",
        runtime_path_invalid: "That folder is not a valid runtime (emulator, platform-tools and system-images required)",
        emu_minimized: "Start emulator minimized",
        emu_minimized_desc: "The emulator window starts minimized; clicking an app or Home brings it up",
        gpu_render: "GPU rendering",
        gpu_desc: "host is fastest; if the picture is black, try swangle / software",
        memory: "Memory",
        memory_desc: "Takes effect after restarting Android",
        cores: "CPU cores",
        cores_suffix: " cores",
        resolution: "Resolution",
        resolution_desc: "Density scales with resolution, text stays readable",
        max_font: "Maximum font",
        max_font_desc: "Sets Android font size to maximum on boot, applies immediately",
        theme_auto: "Auto theme switch",
        theme_auto_desc: "07:00–19:00 Warm Sun, otherwise Deep Night",
        theme: "Theme",
        theme_desc_auto: "Follows the clock while auto switch is on",
        theme_desc_manual: "Manual choice, applies immediately",
        theme_warm: "Warm Sun",
        theme_dark: "Deep Night",
        theme_auto_name: "Auto",
        rerun_onboarding: "Run setup again",
        rerun_desc: "Back to the first-run guide (language, runtime, options)",
        rerun_btn: "Run again",
        lab_body: "Magisk one-click root, shared folder, camera and microphone options are on the way in a later version.",
        language: "Language",
        language_desc: "Interface language, applies immediately",
        runtime_url: "Runtime download URL",
        runtime_url_desc: "Empty = official GitHub Release. A direct link to runtime.zip also works",
        download_runtime: "Download runtime",
        download_runtime_desc: "About 1.35 GB, resumable, verified before unpacking",
        one_click_deploy: "One-click setup",
        one_click_deploy_desc: "Unpack runtime.zip next to the exe, or download it if missing",
        log_show: "Log",
        log_hide: "Hide log",
        ob_welcome_title: "Welcome to DroidNest",
        ob_welcome_body: "Android apps on Windows, each in its own window, with Play Store and root built in. One minute of setup and you're in.",
        ob_runtime_title: "Android runtime",
        ob_runtime_found: "The runtime is ready to go.",
        ob_runtime_deploying: "Setting up the runtime (unpacking and expanding the system image). The first time takes a few minutes — progress below.",
        ob_runtime_missing: "No runtime found yet. Download it here, or put runtime.zip / the runtime folder next to DroidNest and check again.",
        ob_options_title: "Options",
        ob_play: "Play Store",
        ob_play_desc: "On by default, included in the system image.",
        ob_magisk: "Magisk root",
        ob_magisk_desc: "Set up in the Lab after boot; one tap inside Magisk to confirm.",
        ob_lawnchair: "Install Lawnchair",
        ob_lawnchair_desc: "Open-source launcher, downloaded during setup, installed and set as default on first boot.",
        ob_done_title: "All set",
        ob_done_body: "Hit Finish, start Android, and your apps will show up in the list.",
        ob_back: "Back",
        ob_next: "Next",
        ob_skip: "Skip",
        ob_finish: "Finish",
        ob_language_title: "Choose your language",
        lawnchair_downloading: "Downloading Lawnchair… {pct}%",
        lawnchair_downloaded: "Lawnchair downloaded, installs on boot",
        dl_downloading: "Downloading runtime… {pct}% · {speed}",
        dl_verifying: "Verifying the download…",
        dl_failed: "Runtime download failed: {error}",
        dl_retry: "Retry download",
        dl_size: "Runtime package: about {size}",
        dl_done_deploying: "Download verified, unpacking…",
        log_runtime_ready: "Runtime ready: {path}",
        log_deploy_failed: "Runtime setup failed: {error}",
        log_stopped: "Emulator stopped, related processes cleaned up",
        log_apps_count: "{count} apps (including system apps)",
        log_home_app: "Default home app: {name}",
        log_install_ok: "Installed: {name}",
        log_install_failed: "Install failed {name}: {error}",
        log_started_app: "Started {name} (see the emulator window)",
        log_opened_desktop: "Opened the Android home screen (see the emulator window)",
        log_onboarding_done: "Setup complete",
        log_lawnchair_ready: "Lawnchair downloaded, installs and becomes default on boot",
        log_lawnchair_failed: "Lawnchair download failed ({error}), will retry on boot",
        log_dropped_apk: "Dropped APK: {path}",
        log_cleaning: "Cleaning up emulator processes, will close when done…",
        log_no_runtime: "No Android runtime found: download it, or put runtime.zip / the runtime folder next to DroidNest",
        log_found_runtime: "Runtime found: {path}",
        log_still_no_runtime: "Still no runtime: download it, or put runtime.zip next to DroidNest and try again",
        log_deploying_start: "Runtime package found next to the exe, setting up…",
        log_read_apps_failed: "Could not read the app list: {error}",
    }
}

fn zh() -> RawStrings {
    RawStrings {
        nav_apps: "应用",
        nav_install: "安装 APK",
        nav_settings: "设置",
        nav_manual: "使用手册",
        status_need_deploy: "需要部署",
        status_deploying: "部署运行时中…",
        status_stopped: "未启动",
        status_starting: "启动中…",
        status_ready: "运行时已就绪",
        status_stopping: "停止中…",
        hint_no_runtime: "还没找到运行时 —— 可以直接下载，或把 runtime.zip 放到 DroidNest 同一层",
        hint_deploying: "正在部署运行时，第一次需要几分钟",
        hint_stopped: "运行时未启动 —— 点「启动安卓」，或打开任意应用自动开机",
        hint_starting: "安卓启动中，稍等一下…",
        hint_ready: "运行时已就绪 —— 点应用图标打开，或把 APK 拖进来安装",
        hint_stopping: "正在停止并清理进程…",
        start_android: "启动安卓",
        stop: "停止",
        redetect: "重新检测",
        search_apps: "搜索应用",
        refresh_apps: "刷新应用",
        no_runtime_title: "还没找到运行时",
        no_runtime_body: "DroidNest 需要安卓运行时包（约 1.35 GB）。可以直接在这里下载（支持断点续传，下载完会校验），也可以把 runtime.zip 或 runtime 文件夹放到 DroidNest 同一层，再点「重新检测」。",
        deploying_title: "正在部署运行时",
        deploying_body: "正在解压并展开系统镜像，第一次需要几分钟。部署完会自动就绪，不用重启。",
        desktop_fallback: "主屏幕",
        home_screen_sub: "安卓主屏幕",
        no_apps_ready: "还没读到应用列表，点「刷新应用」再试",
        no_apps_stopped: "启动安卓后这里会显示已安装的应用",
        cached_apps_hint: "已缓存的应用 —— 点任意一个，安卓会自动开机并打开",
        drop_title: "把 APK 拖到窗口任意位置",
        drop_sub: "松开鼠标即可安装，安卓没启动会自动先开机",
        choose_apk: "选择 APK 文件",
        install_tip: "提示：32 位 ARM 应用（如旧版微信）在 64 位镜像上会闪退，请装 64 位版 APK。安装结果和失败原因会显示在日志里。",
        drop_overlay: "松开鼠标，安装 APK",
        search_settings: "搜索设置",
        sec_runtime: "运行时与环境",
        sec_performance: "性能与资源",
        sec_display: "显示",
        sec_lab: "实验室",
        runtime_status: "运行时状态",
        runtime_location: "运行时位置",
        runtime_not_found: "未找到（可下载，或把 runtime.zip 放到 exe 同一层）",
        runtime_path_desc: "手动选择运行时文件夹，会记住并在下次优先使用",
        runtime_choose_folder: "选择文件夹",
        runtime_path_invalid: "这个文件夹不是有效的运行时（需要 emulator、platform-tools 和 system-images）",
        emu_minimized: "模拟器窗口最小化启动",
        emu_minimized_desc: "开机后模拟器窗口先最小化，点应用或主屏幕时再打开",
        gpu_render: "GPU 渲染",
        gpu_desc: "host 最快；画面黑屏时换 swangle / software",
        memory: "内存",
        memory_desc: "改完重启安卓生效",
        cores: "核心数",
        cores_suffix: " 核",
        resolution: "分辨率",
        resolution_desc: "密度随分辨率联动，字不会太小",
        max_font: "最大字体",
        max_font_desc: "开机自动把安卓字体调到最大，立即生效",
        theme_auto: "主题自动切换",
        theme_auto_desc: "07:00–19:00 暖阳，其余时间深夜",
        theme: "主题",
        theme_desc_auto: "自动切换开启时按时间走",
        theme_desc_manual: "手动选择，立即生效",
        theme_warm: "暖阳",
        theme_dark: "深夜",
        theme_auto_name: "自动",
        rerun_onboarding: "重新运行引导",
        rerun_desc: "回到首次启动的引导界面（选语言、运行时、选项）",
        rerun_btn: "重新运行",
        lab_body: "Magisk 一键 root、共享文件夹、摄像头与麦克风设置正在路上，后续版本加入。",
        language: "语言",
        language_desc: "界面语言，立即生效",
        runtime_url: "运行时下载地址",
        runtime_url_desc: "留空 = 官方 GitHub Release；也可以填 runtime.zip 的直链",
        download_runtime: "下载运行时",
        download_runtime_desc: "约 1.35 GB，支持断点续传，解压前会校验完整性",
        one_click_deploy: "一键部署",
        one_click_deploy_desc: "解压 exe 同一层的 runtime.zip，没有就自动下载",
        log_show: "日志",
        log_hide: "收起日志",
        ob_welcome_title: "欢迎使用 DroidNest",
        ob_welcome_body: "在 Windows 上运行安卓应用，每个应用自己的窗口，自带 Play 商店和 root。先花一分钟把运行时和选项配好。",
        ob_runtime_title: "安卓运行时",
        ob_runtime_found: "运行时已就绪，可以直接开始。",
        ob_runtime_deploying: "正在部署运行时（解压并展开系统镜像），第一次需要几分钟，进度如下。",
        ob_runtime_missing: "还没找到运行时。可以直接在这里下载，或把 runtime.zip / runtime 文件夹放到 DroidNest 同一层，然后点重新检测。",
        ob_options_title: "选项",
        ob_play: "Play 商店",
        ob_play_desc: "默认开启，系统镜像自带 Google Play。",
        ob_magisk: "Magisk root",
        ob_magisk_desc: "开机后可在实验室里一键配置，需要在 Magisk 里点一下确认。",
        ob_lawnchair: "安装 Lawnchair 桌面",
        ob_lawnchair_desc: "开源桌面，引导时先下载好，首次开机装好并设为默认。",
        ob_done_title: "都配好了",
        ob_done_body: "点完成进入主界面，启动安卓后应用会列出来。",
        ob_back: "上一步",
        ob_next: "下一步",
        ob_skip: "跳过",
        ob_finish: "完成",
        ob_language_title: "选择语言",
        lawnchair_downloading: "正在下载 Lawnchair… {pct}%",
        lawnchair_downloaded: "Lawnchair 已下载好，开机自动安装",
        dl_downloading: "正在下载运行时… {pct}% · {speed}",
        dl_verifying: "正在校验下载文件…",
        dl_failed: "运行时下载失败：{error}",
        dl_retry: "重新下载",
        dl_size: "运行时包大小：约 {size}",
        dl_done_deploying: "下载校验通过，正在解压部署…",
        log_runtime_ready: "运行时就绪：{path}",
        log_deploy_failed: "部署运行时失败：{error}",
        log_stopped: "模拟器已停止，相关进程已清理",
        log_apps_count: "共 {count} 个应用（含系统应用）",
        log_home_app: "默认桌面应用：{name}",
        log_install_ok: "安装成功：{name}",
        log_install_failed: "安装失败 {name}：{error}",
        log_started_app: "已启动 {name}（看模拟器窗口）",
        log_opened_desktop: "已打开安卓桌面（看模拟器窗口）",
        log_onboarding_done: "引导完成",
        log_lawnchair_ready: "Lawnchair 已下载好，开机时自动安装并设为默认桌面",
        log_lawnchair_failed: "Lawnchair 下载失败（{error}），开机时会自动重试",
        log_dropped_apk: "拖入 APK：{path}",
        log_cleaning: "正在清理模拟器进程，清理完自动关闭…",
        log_no_runtime: "没找到安卓运行时：可以直接下载，或把 runtime.zip / runtime 文件夹放到 DroidNest 同一层",
        log_found_runtime: "找到运行时：{path}",
        log_still_no_runtime: "还是没找到运行时：下载一份，或把 runtime.zip 放到 DroidNest 同一层再试",
        log_deploying_start: "检测到同目录运行时包，开始部署…",
        log_read_apps_failed: "读应用列表失败：{error}",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_complete() {
        for lang in Lang::ALL {
            let t = strings(lang);
            // Spot-check core fields are non-empty and translated.
            for s in [
                &t.nav_apps, &t.nav_settings, &t.status_ready,
                &t.download_runtime, &t.theme_warm, &t.theme_dark,
                &t.ob_language_title, &t.sec_lab,
            ] {
                assert!(!s.trim().is_empty(), "{lang:?} empty string");
            }
            assert!(t.dl_downloading.contains("{pct}"), "{lang:?}");
            assert!(t.dl_downloading.contains("{speed}"), "{lang:?}");
            assert!(t.log_install_failed.contains("{name}"), "{lang:?}");
            let manual = manual(lang);
            assert_eq!(manual.len(), 13, "{lang:?} manual sections");
            for (title, body) in &manual {
                assert!(title.len() > 3 && body.len() > 100, "{lang:?} {title}");
            }
            if lang != Lang::En {
                assert_ne!(t.nav_settings, "Settings", "{lang:?} untranslated");
            }
        }
    }

    #[test]
    fn azerbaijani_is_complete_not_english_fallback() {
        assert_eq!(Lang::ALL.len(), 16);
        assert_eq!(Lang::from_code("az"), Lang::Az);
        assert_eq!(Lang::Az.code(), "az");
        assert_eq!(Lang::Az.native_name(), "Azərbaycan dili");
        assert!(!Lang::Az.rtl());
        let t = strings(Lang::Az);
        assert_eq!(t.nav_settings, "Parametrlər");
        assert_eq!(t.nav_apps, "Tətbiqlər");
        assert_ne!(t.hint_ready, strings(Lang::En).hint_ready);
        let manual = manual(Lang::Az);
        assert_eq!(manual.len(), 13);
        assert!(manual[0].0.contains("30 saniyədə"));
        assert!(manual[5].1.contains("16 interfeys dili"));
        assert!(manual[5].1.contains("Azərbaycan dili"));
        // Every bundle resolves for Az (exhaustive matches
        // already forbid a missing arm; spot-check content).
        assert_eq!(keymap_strings(Lang::Az).title, "Düymə təyini");
        assert_eq!(
            android_version_strings(Lang::Az).title,
            "Android versiyası"
        );
        assert_eq!(lab_strings(Lang::Az).camera_off, "Bağlı");
        assert_eq!(
            known_app_label("com.android.settings", Lang::Az),
            Some("Parametrlər")
        );
        assert_eq!(locale_candidates(Lang::Az), &["az", "az-AZ"]);
    }

    #[test]
    fn rtl_strings_are_shaped() {
        for lang in [Lang::Ar, Lang::Ug, Lang::KkArab] {
            let t = strings(lang);
            // Shaped output contains presentation forms, and no
            // unshaped Arabic letters remain in a pure-Arabic label.
            assert!(
                t.nav_apps.chars().any(|c| ('\u{fb50}'..='\u{feff}').contains(&c)),
                "{lang:?} nav_apps not shaped: {:?}",
                t.nav_apps
            );
            assert!(
                !t.nav_apps.chars().any(|c| ('\u{621}'..='\u{64a}').contains(&c)),
                "{lang:?} nav_apps has unshaped letters: {:?}",
                t.nav_apps
            );
        }
    }
}
