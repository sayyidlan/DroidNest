//! Lab （实验室） UI + log strings in all 16 languages.
//! Same pattern as log.rs: raw tables in lab_a/lab_b/lab_c,
//! display-ready (shaped) copies out.

use super::log::current;
use super::Lang;
use crate::rtl;

macro_rules! lab_struct {
    ($($field:ident),* $(,)?) => {
        pub struct LabStrings {
            $(pub $field: String,)*
        }
        pub(super) struct RawLabStrings {
            $(pub(super) $field: &'static str,)*
        }
        impl LabStrings {
            fn from_raw(raw: RawLabStrings, rtl: bool) -> LabStrings {
                LabStrings {
                    $($field: rtl::visual(raw.$field, rtl),)*
                }
            }
        }
    };
}

lab_struct! {
    lab_intro, restart_note,
    google_env, google_env_desc,
    magisk, magisk_desc, magisk_patch_btn, magisk_status_ready,
    magisk_status_missing, magisk_status_off, magisk_busy,
    shared, shared_desc, shared_open_btn, shared_sync_btn,
    mic, mic_desc, audio_out, audio_out_desc,
    camera, camera_desc, camera_virtual, camera_webcam,
    camera_emulated, camera_off,
    vulkan, vulkan_desc,
    render_quality, render_quality_desc,
    quality_high, quality_balanced, quality_performance,
    log_magisk_downloading, log_magisk_installing, log_magisk_pushed,
    log_magisk_wait_tap, log_magisk_ok, log_magisk_failed,
    log_magisk_no_ramdisk, log_magisk_root_verified,
    log_shared_started, log_shared_synced, log_shared_failed,
    log_google_fallback, log_lab_applied,
}

pub fn lab_strings(lang: Lang) -> LabStrings {
    let raw = match lang {
        Lang::En => en(),
        Lang::Zh => zh(),
        Lang::De => super::lab_a::de(),
        Lang::Es => super::lab_a::es(),
        Lang::Fr => super::lab_a::fr(),
        Lang::Pt => super::lab_a::pt(),
        Lang::It => super::lab_a::it(),
        Lang::Ru => super::lab_b::ru(),
        Lang::Ms => super::lab_b::ms(),
        Lang::Kk => super::lab_b::kk(),
        Lang::Hi => super::lab_b::hi(),
        Lang::Bn => super::lab_b::bn(),
        Lang::Ar => super::lab_c::ar(),
        Lang::Ug => super::lab_c::ug(),
        Lang::KkArab => super::lab_c::kk_arab(),
        Lang::Az => super::az::lab_az(),
    };
    LabStrings::from_raw(raw, lang.rtl())
}

/// Lab strings in the current UI language (background threads).
pub fn lab_log() -> LabStrings {
    lab_strings(current())
}

fn en() -> RawLabStrings {
    RawLabStrings {
        lab_intro: "Experimental switches. Every one of them really does something; most apply on the next Android start.",
        restart_note: "Applies next time Android starts.",
        google_env: "Google environment",
        google_env_desc: "On: Google Play image with Play Store and Google services. Off: clean AOSP image without Google services, if one is installed. Switching image wipes Android data on next start.",
        magisk: "Magisk root",
        magisk_desc: "Boot with a Magisk-patched ramdisk for root. Patching is fully automatic: one click here, no steps inside the Magisk app. After that this switch turns root on and off.",
        magisk_patch_btn: "Patch with Magisk",
        magisk_status_ready: "Patched ramdisk ready. Root applies on next start.",
        magisk_status_missing: "No patched ramdisk yet. Start Android, then tap Patch with Magisk.",
        magisk_status_off: "Root is off. Android boots with the stock ramdisk.",
        magisk_busy: "Working… watch the log.",
        shared: "Shared folder",
        shared_desc: "Files in the DroidNestShared folder on this PC sync both ways with /sdcard/DroidNestShared in Android, every few seconds while Android runs.",
        shared_open_btn: "Open folder",
        shared_sync_btn: "Sync now",
        mic: "Microphone input",
        mic_desc: "Android apps can use this PC's microphone.",
        audio_out: "Audio output",
        audio_out_desc: "Android sound plays through this PC's speakers.",
        camera: "Camera",
        camera_desc: "Camera source for Android apps, front and back. Default: Host webcam (webcam0); no webcam found falls back to Emulated. Virtual scene is a 3D room and needs its assets.",
        camera_virtual: "Virtual scene",
        camera_webcam: "Host webcam",
        camera_emulated: "Emulated",
        camera_off: "Off",
        vulkan: "Vulkan driver",
        vulkan_desc: "On: apps can use the host Vulkan driver. Off: launch with Vulkan disabled — the fix for Vulkan driver crashes and black screens.",
        render_quality: "Render quality",
        render_quality_desc: "Android UI renderer for apps started after the change: High uses Skia Vulkan, Balanced Skia OpenGL, Performance the legacy OpenGL pipeline.",
        quality_high: "High",
        quality_balanced: "Balanced",
        quality_performance: "Performance",
        log_magisk_downloading: "Downloading the official Magisk app…",
        log_magisk_installing: "Installing the Magisk app in Android…",
        log_magisk_pushed: "Patching the ramdisk automatically, no tap needed…",
        log_magisk_wait_tap: "Automatic patch failed, manual fallback: in Magisk tap Install, then Select and patch a file, choose boot.img in Download (not ramdisk.img), then Start. Waiting…",
        log_magisk_ok: "Magisk patched ramdisk saved. Restart Android and root is on.",
        log_magisk_failed: "Magisk patch failed: {error}",
        log_magisk_no_ramdisk: "Magisk root is on but no patched ramdisk exists yet, booting without root. Use Lab, Patch with Magisk.",
        log_magisk_root_verified: "Root verified: {version}",
        log_shared_started: "Shared folder syncing: {path} and /sdcard/DroidNestShared",
        log_shared_synced: "Shared folder synced: {up} up, {down} down.",
        log_shared_failed: "Shared folder sync failed: {error}",
        log_google_fallback: "Google environment is off but no clean AOSP image is installed, using the Google Play image. Install an AOSP image to use the off state.",
        log_lab_applied: "Lab settings applied: {what}",
    }
}

fn zh() -> RawLabStrings {
    RawLabStrings {
        lab_intro: "实验性开关，每个都真的生效；大多在下次启动安卓时应用。",
        restart_note: "下次启动安卓时生效。",
        google_env: "谷歌环境",
        google_env_desc: "开：带 Play 商店和谷歌服务的镜像。关：用干净的 AOSP 镜像（需已安装），没有谷歌服务。换镜像会在下次启动时清空安卓数据。",
        magisk: "Magisk root",
        magisk_desc: "用 Magisk 修补过的 ramdisk 开机获得 root。修补全自动：点一下这里就行，Magisk 里不用做任何步骤。之后这个开关控制 root 开关。",
        magisk_patch_btn: "用 Magisk 修补",
        magisk_status_ready: "修补好的 ramdisk 已就绪，下次启动 root 生效。",
        magisk_status_missing: "还没有修补好的 ramdisk。先启动安卓，再点「用 Magisk 修补」。",
        magisk_status_off: "root 已关，安卓用原版 ramdisk 开机。",
        magisk_busy: "处理中…看日志。",
        shared: "共享文件夹",
        shared_desc: "这台电脑 DroidNestShared 文件夹里的文件，与安卓 /sdcard/DroidNestShared 双向同步，安卓运行时每几秒同步一次。",
        shared_open_btn: "打开文件夹",
        shared_sync_btn: "立即同步",
        mic: "麦克风输入",
        mic_desc: "安卓应用能用这台电脑的麦克风。",
        audio_out: "音频输出",
        audio_out_desc: "安卓声音从这台电脑的扬声器播放。",
        camera: "摄像头",
        camera_desc: "安卓应用的摄像头来源，前置后置都是。默认电脑摄像头（webcam0），找不到摄像头自动用模拟摄像头。虚拟场景是 3D 房间，需要素材。",
        camera_virtual: "虚拟场景",
        camera_webcam: "电脑摄像头",
        camera_emulated: "模拟摄像头",
        camera_off: "关闭",
        vulkan: "Vulkan 驱动",
        vulkan_desc: "开：应用能用宿主 Vulkan 驱动。关：启动时禁用 Vulkan，专治 Vulkan 驱动崩溃和黑屏。",
        render_quality: "渲染质量",
        render_quality_desc: "改完之后启动的应用用的安卓界面渲染器：高画质用 Skia Vulkan，均衡用 Skia OpenGL，性能优先用旧版 OpenGL 管线。",
        quality_high: "高画质",
        quality_balanced: "均衡",
        quality_performance: "性能优先",
        log_magisk_downloading: "正在下载官方 Magisk 应用…",
        log_magisk_installing: "正在安卓里安装 Magisk 应用…",
        log_magisk_pushed: "正在自动修补 ramdisk，不用点任何东西…",
        log_magisk_wait_tap: "自动修补失败，走手动容错：在 Magisk 里点「安装」→「选择并修补一个文件」→ 选 Download 里的 boot.img（不要选 ramdisk.img）→「开始」。等待中…",
        log_magisk_ok: "Magisk 修补好的 ramdisk 已保存。重启安卓 root 就生效。",
        log_magisk_failed: "Magisk 修补失败：{error}",
        log_magisk_no_ramdisk: "Magisk root 开着但还没有修补好的 ramdisk，先无 root 开机。用实验室里的「用 Magisk 修补」。",
        log_magisk_root_verified: "root 已确认：{version}",
        log_shared_started: "共享文件夹同步中：{path} 与 /sdcard/DroidNestShared",
        log_shared_synced: "共享文件夹已同步：上传 {up}，下载 {down}。",
        log_shared_failed: "共享文件夹同步失败：{error}",
        log_google_fallback: "谷歌环境已关但没有干净的 AOSP 镜像，先用 Google Play 镜像。装上 AOSP 镜像后关才生效。",
        log_lab_applied: "实验室设置已应用：{what}",
    }
}
