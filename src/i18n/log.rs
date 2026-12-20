//! Log / background-error message templates in all 16 languages.
//!
//! Background threads (emulator, runtime deploy, adb, download)
//! produce log lines and error strings far from the UI. They read
//! the current UI language from a process-wide atomic (set at
//! startup and on every language switch) and format through these
//! templates, so the log always follows the interface language.
//! Technical details (paths, GPU names, exit codes, tool output)
//! are substituted as-is via {placeholders}.

use super::Lang;
use crate::rtl;
use std::sync::atomic::{AtomicU8, Ordering};

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_current(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::SeqCst);
}

pub fn current() -> Lang {
    // Lang discriminants follow declaration order in i18n.rs.
    match CURRENT.load(Ordering::SeqCst) {
        1 => Lang::Zh,
        2 => Lang::De,
        3 => Lang::Es,
        4 => Lang::Fr,
        5 => Lang::Pt,
        6 => Lang::Ru,
        7 => Lang::It,
        8 => Lang::Ug,
        9 => Lang::Bn,
        10 => Lang::Hi,
        11 => Lang::Ms,
        12 => Lang::Kk,
        13 => Lang::KkArab,
        14 => Lang::Ar,
        15 => Lang::Az,
        _ => Lang::En,
    }
}

macro_rules! log_struct {
    ($($field:ident),* $(,)?) => {
        pub struct LogStrings {
            $(pub $field: String,)*
        }
        pub(super) struct RawLogStrings {
            $(pub(super) $field: &'static str,)*
        }
        impl LogStrings {
            fn from_raw(raw: RawLogStrings, rtl: bool) -> LogStrings {
                LogStrings {
                    $($field: rtl::visual(raw.$field, rtl),)*
                }
            }
        }
    };
}

log_struct! {
    starting_emulator, wipe_suffix, emulator_already, actual_render,
    render_unknown, software_retry, software_warning, android_ready,
    gpu_failed, emulator_failed, start_cancelled, emulator_exited,
    log_tail, adb_state, adb_unauthorized, adb_offline, boot_timeout,
    no_device,
    acore_detected, contacts, telephony, cleared_data, clear_failed,
    acore_fixed, still_crashing, acore_unfixed,
    lawnchair_downloading, lawnchair_dl_failed_fallback,
    lawnchair_installed, lawnchair_install_failed, lawnchair_default,
    lawnchair_default_failed, lawnchair_incomplete,
    no_apps, no_launch, start_app_failed, open_home_failed,
    pm_not_ready, icon_ok, icon_failed, android_started_lawnchair,
    emu_window, emu_window_missing, emu_minimized_log, topmost_still,
    topmost_cleared, window_moved, window_desc, exe_unreadable,
    unpacking_runtime, unpack_progress, unpack_done,
    runtime_incomplete, expanding, expand_done, runtime_unusable,
    download_resume, runtime_folder_incomplete, parts_start,
    part_skip, merging, deploy_done,
    err_failed, err_open, err_create, err_read, err_write,
    err_corrupt, err_not_package, err_incomplete, err_size_mismatch,
    err_empty, err_checksum, err_http, err_release, err_no_asset,
    err_too_small, err_bad_image, err_no_home, err_missing_tool,
    err_timeout, err_icon, err_unpack_incomplete, err_expand_verify,
    err_download_interrupted,
}

/// Log templates in the current UI language, display-ready.
pub fn log() -> LogStrings {
    let lang = current();
    let raw = match lang {
        Lang::En => en(),
        Lang::Zh => zh(),
        Lang::De => super::log_a::de(),
        Lang::Es => super::log_a::es(),
        Lang::Fr => super::log_a::fr(),
        Lang::Pt => super::log_a::pt(),
        Lang::It => super::log_a::it(),
        Lang::Ru => super::log_b::ru(),
        Lang::Ms => super::log_b::ms(),
        Lang::Kk => super::log_b::kk(),
        Lang::Hi => super::log_b::hi(),
        Lang::Bn => super::log_b::bn(),
        Lang::Ar => super::log_c::ar(),
        Lang::Ug => super::log_c::ug(),
        Lang::KkArab => super::log_c::kk_arab(),
        Lang::Az => super::az::log_az(),
    };
    LogStrings::from_raw(raw, lang.rtl())
}

/// Fill a {placeholder}; Arabic-script values are shaped first so
/// they render correctly inside a shaped template.
pub fn fill(tpl: &str, key: &str, value: &str) -> String {
    let value = if rtl::has_arabic(value) {
        rtl::visual(value, current().rtl())
    } else {
        value.to_string()
    };
    tpl.replace(&format!("{{{key}}}"), &value)
}

fn en() -> RawLogStrings {
    RawLogStrings {
        starting_emulator: "Starting emulator (GPU: {gpu}){wipe}…",
        wipe_suffix: ", first run / image change resets data",
        emulator_already: "Emulator already running, taking over",
        actual_render: "Actual rendering: {render}",
        render_unknown: "Could not confirm the actual rendering backend",
        software_retry: "GPU {gpu} fell back to software rendering, retrying with the next backend…",
        software_warning: "Warning: software rendering is active and will feel slow; change GPU mode in Settings and restart Android",
        android_ready: "Android ready (GPU: {gpu})",
        gpu_failed: "GPU {gpu} failed to start: {error}",
        emulator_failed: "Emulator failed to start: {error}",
        start_cancelled: "Start cancelled",
        emulator_exited: "Emulator process exited early ({status})",
        log_tail: ", log tail:\n{tail}",
        adb_state: "adb state: {state}",
        adb_unauthorized: "adb unauthorized: an old snapshot/data holds an unauthorized state. Repair authorization once, or wipe Android data and retry",
        adb_offline: "adb stuck offline: likely an unauthorized state in an old snapshot; wipe Android data or repair authorization, then retry",
        boot_timeout: "Timed out waiting for Android to boot (adb state: {state}), log at {path}",
        no_device: "no device",
        acore_detected: "Contacts process (android.process.acore) crashed {count} times, auto-fixing…",
        contacts: "contacts",
        telephony: "telephony",
        cleared_data: "Cleared {label} system data ({package}), waiting to confirm…",
        clear_failed: "Failed to clear {label} system data: {error}",
        acore_fixed: "Contacts process crash auto-fixed, it will not pop up again",
        still_crashing: "Still crashing after clearing {label}, trying the next step…",
        acore_unfixed: "Contacts process is still crashing and the auto-fix did not hold; try wiping Android data",
        lawnchair_downloading: "Downloading Lawnchair…",
        lawnchair_dl_failed_fallback: "Lawnchair download failed ({error}), using the system home for now; retry in the Lab",
        lawnchair_installed: "Lawnchair installed",
        lawnchair_install_failed: "Lawnchair install failed: {error}",
        lawnchair_default: "Lawnchair set as the default home app",
        lawnchair_default_failed: "Lawnchair installed but could not be set as default home (system refused)",
        lawnchair_incomplete: "Lawnchair download did not finish",
        no_apps: "query-activities returned no apps",
        no_launch: "No launch screen found for {package}: {error}",
        start_app_failed: "Failed to start {package}: {error}",
        open_home_failed: "Failed to open the home screen: {error}",
        pm_not_ready: "Package manager not ready yet: {error}",
        icon_ok: "Icon extracted: {package}",
        icon_failed: "Icon extraction failed: {package} ({error})",
        android_started_lawnchair: "Android started, installing Lawnchair as the default home…",
        emu_window: "Emulator window: {desc}",
        emu_window_missing: "Warning: emulator window not found by the sweep",
        emu_minimized_log: "Minimized the emulator window: {desc}",
        topmost_still: "Warning: topmost still set after clearing it: {desc}",
        topmost_cleared: "Cleared emulator window topmost: {desc} (verified topmost=no)",
        window_moved: "Moved the emulator window back on screen: {desc} from ({x1},{y1}) to ({x2},{y2})",
        window_desc: "title \"{title}\" pid {pid} exe {exe}",
        exe_unreadable: "unreadable (permission)",
        unpacking_runtime: "Unpacking the runtime ({gb} GB to {path})…",
        unpack_progress: "Unpacking the runtime… {pct}%",
        unpack_done: "Runtime unpacked",
        runtime_incomplete: "Unpacked, but the runtime is incomplete (emulator/adb missing); runtime.zip may be incomplete — download it again",
        expanding: "Expanding {name} ({mb} MB, first start takes a few minutes)…",
        expand_done: "{name} expanded",
        runtime_unusable: "Runtime still unusable after setup (system image missing?); runtime.zip may be incomplete",
        download_resume: "The last runtime download did not finish; it can resume",
        runtime_folder_incomplete: "Runtime folder is incomplete (system image missing); downloading again can repair it",
        parts_start: "Runtime package {gb} GB ({count} parts), starting download…",
        part_skip: "{name} already downloaded and verified, skipping",
        merging: "Download verified, merging the runtime package…",
        deploy_done: "Runtime setup complete, installer files cleaned up",
        err_failed: "{what} failed: {error}",
        err_open: "Cannot open {what}: {error}",
        err_create: "Cannot create {what}: {error}",
        err_read: "Cannot read {what}: {error}",
        err_write: "Cannot write {what}: {error}",
        err_corrupt: "{what} is damaged: {error}",
        err_not_package: "{what} is not a runtime package (no emulator\\emulator.exe inside)",
        err_incomplete: "Download incomplete: {done}/{size} bytes (progress kept, retry to resume)",
        err_size_mismatch: "Downloaded file size does not match; deleted, please download again",
        err_empty: "Download failed: the file is empty",
        err_checksum: "Download verification failed (SHA-256 mismatch); deleted, please download again",
        err_http: "Download failed: server returned HTTP {status}",
        err_release: "Could not get runtime release info: {error}",
        err_no_asset: "The latest release has no runtime package (runtime.zip); put runtime.zip next to the exe manually",
        err_too_small: "{what} is too small ({size} bytes), not a complete image",
        err_bad_image: "{what} is not a valid ext4 image (magic mismatch)",
        err_no_home: "Cannot find the user home directory",
        err_missing_tool: "{what} is missing from the emulator runtime",
        err_timeout: "{what} timed out",
        err_icon: "Icon: {error}",
        err_unpack_incomplete: "Unpacking {what} incomplete: {done}/{size} bytes; runtime.zip may be damaged — download it again",
        err_expand_verify: "Verification after expanding {what} failed: {error} (the package may be damaged — download it again)",
        err_download_interrupted: "Download interrupted (progress kept, retry to resume): {error}",
    }
}

fn zh() -> RawLogStrings {
    RawLogStrings {
        starting_emulator: "启动模拟器（GPU: {gpu}）{wipe}…",
        wipe_suffix: "，首次/换镜像需重置数据",
        emulator_already: "检测到模拟器已经在运行，直接接管",
        actual_render: "实际渲染：{render}",
        render_unknown: "未能确认实际渲染后端",
        software_retry: "GPU {gpu} 实际跑的是软件渲染，换下一个后端重试…",
        software_warning: "警告：当前是软件渲染，会比较卡；可在设置里换 GPU 模式后重启安卓",
        android_ready: "安卓已就绪（GPU: {gpu}）",
        gpu_failed: "GPU {gpu} 启动失败：{error}",
        emulator_failed: "模拟器启动失败：{error}",
        start_cancelled: "启动已取消",
        emulator_exited: "模拟器进程提前退出（{status}）",
        log_tail: "，日志尾巴：\n{tail}",
        adb_state: "adb 状态：{state}",
        adb_unauthorized: "adb 未授权（unauthorized）：旧快照/数据里存了未授权状态。先修复一次授权，或清空安卓数据后重试",
        adb_offline: "adb 一直 offline：多半是旧快照里的未授权状态，清空安卓数据或修复授权后重试",
        boot_timeout: "等待安卓开机超时（adb 状态：{state}），日志在 {path}",
        no_device: "无设备",
        acore_detected: "检测到联系人进程（android.process.acore）崩溃 {count} 次，正在自动修复…",
        contacts: "联系人",
        telephony: "电话",
        cleared_data: "已清除{label}系统数据（{package}），等待确认…",
        clear_failed: "清除{label}系统数据失败：{error}",
        acore_fixed: "联系人进程崩溃已自动修复，不会再弹了",
        still_crashing: "清完{label}还在崩，继续下一步…",
        acore_unfixed: "联系人进程仍在崩溃，自动修复没压住；可尝试清空安卓数据",
        lawnchair_downloading: "正在下载 Lawnchair 桌面…",
        lawnchair_dl_failed_fallback: "Lawnchair 下载失败（{error}），先用系统桌面，可在实验室里重试",
        lawnchair_installed: "Lawnchair 已安装",
        lawnchair_install_failed: "Lawnchair 安装失败：{error}",
        lawnchair_default: "已把 Lawnchair 设为默认桌面",
        lawnchair_default_failed: "Lawnchair 已安装但没能设为默认桌面（系统拒绝）",
        lawnchair_incomplete: "Lawnchair 下载未完成",
        no_apps: "query-activities 没返回任何应用",
        no_launch: "找不到 {package} 的启动界面：{error}",
        start_app_failed: "启动 {package} 失败：{error}",
        open_home_failed: "打开桌面失败：{error}",
        pm_not_ready: "pm 还没就绪：{error}",
        icon_ok: "图标已提取：{package}",
        icon_failed: "图标提取失败：{package}（{error}）",
        android_started_lawnchair: "安卓已启动，正在把 Lawnchair 装好并设为默认桌面…",
        emu_window: "模拟器窗口：{desc}",
        emu_window_missing: "警告：没有找到模拟器窗口",
        emu_minimized_log: "已最小化模拟器窗口：{desc}",
        topmost_still: "警告：取消置顶后复查 topmost 仍为是：{desc}",
        topmost_cleared: "已取消模拟器窗口置顶：{desc}（复查 topmost=否）",
        window_moved: "已把模拟器窗口移回屏幕内：{desc} 从 ({x1},{y1}) 移到 ({x2},{y2})",
        window_desc: "标题「{title}」pid {pid} exe {exe}",
        exe_unreadable: "读不到（权限）",
        unpacking_runtime: "正在解压运行时（共 {gb} GB，解压到 {path}）…",
        unpack_progress: "解压运行时… {pct}%",
        unpack_done: "运行时解压完成",
        runtime_incomplete: "解压完了但运行时不完整（缺 emulator/adb），runtime.zip 可能不完整，重新下载一份再试",
        expanding: "正在展开 {name}（{mb} MB，第一次启动需要几分钟）…",
        expand_done: "{name} 展开完成",
        runtime_unusable: "运行时部署后仍不可用（缺系统镜像？），runtime.zip 可能不完整",
        download_resume: "上次运行时下载没下完，可以断点续传",
        runtime_folder_incomplete: "运行时文件夹不完整（缺系统镜像），重新下载可以修复",
        parts_start: "运行时包共 {gb} GB（{count} 个部分），开始下载…",
        part_skip: "{name} 已下载且校验通过，跳过",
        merging: "下载校验通过，正在合并运行时包…",
        deploy_done: "运行时部署完成，安装包已清理",
        err_failed: "{what} 失败：{error}",
        err_open: "打不开 {what}：{error}",
        err_create: "建不了 {what}：{error}",
        err_read: "读不了 {what}：{error}",
        err_write: "写 {what} 失败：{error}",
        err_corrupt: "{what} 损坏：{error}",
        err_not_package: "{what} 不是运行时包（里面没有 emulator\\emulator.exe）",
        err_incomplete: "下载不完整：{done}/{size} 字节（进度已保留，重试点续传）",
        err_size_mismatch: "下载文件大小对不上，已删除，请重新下载",
        err_empty: "下载失败：文件是空的",
        err_checksum: "下载文件校验失败（SHA-256 对不上），已删除，请重新下载",
        err_http: "下载失败：服务器返回 HTTP {status}",
        err_release: "查不到运行时发布信息：{error}",
        err_no_asset: "最新发布里没有运行时包（runtime.zip），请手动把 runtime.zip 放到 exe 同一层",
        err_too_small: "{what} 太小（{size} 字节），不是完整镜像",
        err_bad_image: "{what} 不是有效的 ext4 镜像（魔数对不上）",
        err_no_home: "找不到用户主目录",
        err_missing_tool: "模拟器运行时里缺 {what}",
        err_timeout: "{what} 超时",
        err_icon: "图标：{error}",
        err_unpack_incomplete: "解压 {what} 不完整：{done}/{size} 字节，runtime.zip 可能损坏，重新下载再试",
        err_expand_verify: "展开 {what} 后校验失败：{error}（运行时包可能损坏，重新下载再试）",
        err_download_interrupted: "下载中断（已保留进度，可重试续传）：{error}",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_templates_all_languages() {
        for lang in Lang::ALL {
            set_current(lang);
            let l = log();
            for s in [
                &l.starting_emulator,
                &l.android_ready,
                &l.acore_detected,
                &l.err_failed,
                &l.unpacking_runtime,
                &l.emu_window,
            ] {
                assert!(!s.trim().is_empty(), "{lang:?} empty log template");
            }
            assert!(l.starting_emulator.contains("{gpu}"), "{lang:?}");
            assert!(l.err_failed.contains("{what}"), "{lang:?}");
            assert!(l.err_failed.contains("{error}"), "{lang:?}");
            assert!(l.window_moved.contains("{x1}"), "{lang:?}");
            if lang != Lang::En && lang != Lang::Zh {
                assert_ne!(l.android_ready, en().android_ready, "{lang:?} untranslated");
            }
        }
        set_current(Lang::En);
    }
}
