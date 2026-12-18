//! Win32 window manners for the emulator's own Qt window.
//!
//! In this version the emulator window IS the Android screen, so it must
//! stay visible — but on Sayyid's machine it pins itself over his
//! browser, half off the top of the screen. History:
//! - 0.7.2: title match + clear WS_EX_TOPMOST once a second. Not enough.
//! - 0.7.3: process match + 300ms sweep + one counter-raise after boot.
//!   His log proved matching works and the counter-raise fired
//!   ("已压回 DroidNest 后面"), yet the window was STILL pinned over the
//!   browser half off-screen: one push-back is not enough, the emulator
//!   re-raises itself (and WS_EX_TOPMOST may still have been set when we
//!   sent it behind, so the demotion never stuck).
//! - 0.7.4: continuous enforcement (demote behind DroidNest during a
//!   grace period). Overshot: Sayyid wants the Android screen visible
//!   and usable, just not pinned on top of everything and not half
//!   off-screen. "为什么要压回后面"
//! - 1.0.0: push-behind removed entirely. The emulator window now
//!   behaves like any normal app window. The sweep only:
//!   * clears WS_EX_TOPMOST whenever set (verified by reading the
//!     ex-style back, result logged) — topmost is never user intent;
//!   * clamps the window fully into the monitor work area if it is
//!     partially off-screen (smallest move, z-order untouched);
//!   * applies the optional minimized-start escape hatch (settings
//!     toggle), restored when the user clicks an app / Lawnchair.
//!   Matching is title-or-process-name in any directory (his runtime
//!   lives at D:\DroidNest\resources\runtime; a runtime-dir prefix
//!   check must never be the thing that fails). Every candidate is
//!   logged with title, pid and full exe path, and every action is
//!   logged (caller adds a timestamp).
//!
//! Also: DWM border/caption color for our own frameless window, so
//! Win11 doesn't draw a hard black outline around it.
//!
//! No-ops on non-Windows so host tests still compile.

use std::path::Path;

/// What one sweep observed/did, for log-panel diagnostics.
#[derive(Default, Debug)]
pub struct SweepReport {
    /// Candidate emulator windows: "标题「…」pid N exe <path>".
    /// Caller dedups so each window is announced once per boot.
    pub seen: Vec<String>,
    /// Enforcement actions taken this sweep, fully worded log lines.
    pub actions: Vec<String>,
    /// Minimized-start was applied this sweep.
    pub minimized: bool,
    /// Main emulator window top-left (physical pixels), reported
    /// only while the window sits fully inside the work area, so
    /// the caller can persist where the user left it without
    /// recording off-screen boot transients.
    pub emu_pos: Option<(i32, i32)>,
    /// Initial placement was applied (or already correct) this
    /// sweep; caller disarms placement once true.
    pub placed: bool,
}

/// Window-manners sweep: clear topmost, clamp on-screen, optional
/// minimized start. Never touches z-order otherwise — the emulator
/// window is the Android screen and stays where the user puts it.
/// `minimize` = apply the minimized-start escape hatch (caller arms
/// it once per boot). `place` = initial placement target: the
/// user's saved position (None inside = center it), applied the
/// first sweep the main window appears — the emulator has no
/// window-position command-line option (37.4.2.0 rejects it), so
/// placement happens here, immediately on spawn. Caller passes
/// Some(..) until report.placed, then None.
pub fn sweep_emulator_windows(
    runtime_root: Option<&Path>,
    minimize: bool,
    place: Option<Option<(i32, i32)>>,
) -> SweepReport {
    #[cfg(windows)]
    {
        imp::sweep(runtime_root, minimize, place)
    }
    #[cfg(not(windows))]
    {
        let _ = (runtime_root, minimize, place);
        SweepReport::default()
    }
}

/// Restore (un-minimize) + foreground the emulator window. Called
/// when the user clicks an app / the desktop tile.
pub fn restore_emulator_window() {
    #[cfg(windows)]
    imp::restore_emulator_window();
}

/// Set our frameless window's DWM border/caption color to the theme
/// surface so Win11 draws no black outline around it.
pub fn set_main_window_border(r: u8, g: u8, b: u8, dark: bool) {
    #[cfg(windows)]
    imp::set_main_window_border(r, g, b, dark);
    #[cfg(not(windows))]
    let _ = (r, g, b, dark);
}

/// Local hour of day (0-23), for theme auto-switching.
pub fn local_hour() -> u32 {
    #[cfg(windows)]
    {
        imp::local_hour()
    }
    #[cfg(not(windows))]
    {
        12
    }
}

/// Local clock "HH:MM:SS" for timestamping enforcement log lines.
pub fn local_clock() -> String {
    #[cfg(windows)]
    {
        imp::local_clock()
    }
    #[cfg(not(windows))]
    {
        "00:00:00".to_string()
    }
}

/// Pure matcher (unit-tested): emulator process image NAME, any
/// directory. Deliberately directory-agnostic — the runtime may live
/// anywhere (same-folder deploy, Electron install, …).
pub fn is_emulator_exe_name(exe_path: &str) -> bool {
    let norm = exe_path.replace('/', "\\").to_lowercase();
    let name = norm.rsplit('\\').next().unwrap_or("");
    name == "emulator.exe"
        || (name.starts_with("qemu-system-") && name.ends_with(".exe"))
}

/// Pure matcher (unit-tested): is this process image under our
/// runtime dir? Kept for diagnostics; matching no longer requires it.
pub fn is_our_emulator_exe(exe_path: &str, runtime_root: Option<&str>) -> bool {
    if !is_emulator_exe_name(exe_path) {
        return false;
    }
    match runtime_root {
        None => true,
        Some(root) => {
            let norm = exe_path.replace('/', "\\").to_lowercase();
            let root = root.replace('/', "\\").to_lowercase();
            let root = root.trim_end_matches('\\');
            norm.starts_with(root) && norm[root.len()..].starts_with('\\')
        }
    }
}

/// Title matcher (unit-tested): any Android Emulator window, any AVD.
pub fn is_emulator_title(title: &str) -> bool {
    title.contains("Android Emulator") || title.contains("Extended Controls")
}

/// Clamp a window rect fully inside the work area with the smallest
/// possible move. Pure math (unit-tested), physical pixels.
/// Returns the new (left, top); equal to the input if already inside.
pub fn clamp_rect(
    work: (i32, i32, i32, i32), // left, top, right, bottom
    rect: (i32, i32, i32, i32), // left, top, right, bottom
) -> (i32, i32) {
    let (wl, wt, wr, wb) = work;
    let (l, t, r, b) = rect;
    let w = (r - l).max(1);
    let h = (b - t).max(1);
    // Window bigger than the work area: pin to top-left so the
    // title bar is reachable.
    let x = if w >= wr - wl {
        wl
    } else {
        l.clamp(wl, wr - w)
    };
    let y = if h >= wb - wt {
        wt
    } else {
        t.clamp(wt, wb - h)
    };
    (x, y)
}

/// Clamp a window rect fully inside the work area, preferring the
/// spot right of the main window when it fits, else centered.
/// Pure math (unit-tested). All values in physical pixels.
pub fn place_rect(
    work: (i32, i32, i32, i32), // left, top, right, bottom
    win_w: i32,
    win_h: i32,
    main: Option<(i32, i32, i32, i32)>,
) -> (i32, i32) {
    let (wl, wt, wr, wb) = work;
    let w = win_w.min(wr - wl).max(1);
    let h = win_h.min(wb - wt).max(1);
    // Prefer right of the main window if the whole window fits there.
    if let Some((_, _, mr, _)) = main {
        let x = mr + 12;
        if x + w <= wr {
            let y = wt + ((wb - wt - h) / 2).max(0);
            return (x, y);
        }
    }
    let x = wl + ((wr - wl - w) / 2).max(0);
    let y = wt + ((wb - wt - h) / 2).max(0);
    (x.clamp(wl, (wr - w).max(wl)), y.clamp(wt, (wb - h).max(wt)))
}

#[cfg(windows)]
mod imp {
    use super::{clamp_rect, is_emulator_exe_name, is_emulator_title, place_rect, SweepReport};
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::Path;

    type Hwnd = *mut core::ffi::c_void;
    type Bool = i32;

    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOPMOST: isize = 0x0000_0008;
    const HWND_NOTOPMOST: isize = -2;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SW_MINIMIZE: i32 = 6;
    const SW_RESTORE: i32 = 9;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    // DWMWINDOWATTRIBUTE
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_TEXT_COLOR: u32 = 36;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        flags: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: extern "system" fn(Hwnd, isize) -> Bool, lparam: isize) -> Bool;
        fn GetWindowTextW(hwnd: Hwnd, buf: *mut u16, max: i32) -> i32;
        fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
        fn SetWindowPos(
            hwnd: Hwnd,
            insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> Bool;
        fn IsWindowVisible(hwnd: Hwnd) -> Bool;
        fn IsIconic(hwnd: Hwnd) -> Bool;
        fn ShowWindow(hwnd: Hwnd, cmd: i32) -> Bool;
        fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        fn SetForegroundWindow(hwnd: Hwnd) -> Bool;
        fn BringWindowToTop(hwnd: Hwnd) -> Bool;
        fn GetForegroundWindow() -> Hwnd;
        fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> Bool;
        fn MonitorFromWindow(hwnd: Hwnd, flags: u32) -> Hwnd;
        fn GetMonitorInfoW(monitor: Hwnd, info: *mut MonitorInfo) -> Bool;
        fn SystemParametersInfoW(
            action: u32,
            param: u32,
            pv_param: *mut core::ffi::c_void,
            win_ini: u32,
        ) -> Bool;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: Bool, pid: u32) -> Hwnd;
        fn QueryFullProcessImageNameW(
            process: Hwnd,
            flags: u32,
            buf: *mut u16,
            size: *mut u32,
        ) -> Bool;
        fn CloseHandle(handle: Hwnd) -> Bool;
        fn GetLocalTime(st: *mut SystemTime);
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: Hwnd,
            attribute: u32,
            value: *const core::ffi::c_void,
            size: u32,
        ) -> i32;
    }

    struct WinInfo {
        hwnd: Hwnd,
        title: String,
        pid: u32,
        visible: bool,
    }

    extern "system" fn enum_cb(hwnd: Hwnd, lparam: isize) -> Bool {
        unsafe {
            // Include invisible windows too: during boot the Qt
            // window may exist before WS_VISIBLE, and matching must
            // not depend on that timing.
            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            let title = if len > 0 {
                OsString::from_wide(&buf[..len as usize])
                    .to_string_lossy()
                    .into_owned()
            } else {
                String::new()
            };
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let out = &mut *(lparam as *mut Vec<WinInfo>);
            out.push(WinInfo {
                hwnd,
                title,
                pid,
                visible: IsWindowVisible(hwnd) != 0,
            });
            1
        }
    }

    fn all_windows() -> Vec<WinInfo> {
        let mut out: Vec<WinInfo> = Vec::new();
        unsafe {
            EnumWindows(enum_cb, &mut out as *mut Vec<WinInfo> as isize);
        }
        out
    }

    fn process_image(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(handle);
            if ok == 0 {
                return None;
            }
            Some(
                OsString::from_wide(&buf[..size as usize])
                    .to_string_lossy()
                    .into_owned(),
            )
        }
    }

    fn window_rect(hwnd: Hwnd) -> Option<Rect> {
        unsafe {
            let mut r = Rect::default();
            if GetWindowRect(hwnd, &mut r) == 0 {
                None
            } else {
                Some(r)
            }
        }
    }

    fn work_area(hwnd: Hwnd) -> Option<Rect> {
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if monitor.is_null() {
                return None;
            }
            let mut info = MonitorInfo {
                cb_size: std::mem::size_of::<MonitorInfo>() as u32,
                rc_monitor: Rect::default(),
                rc_work: Rect::default(),
                flags: 0,
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                None
            } else {
                Some(info.rc_work)
            }
        }
    }

    fn main_window(windows: &[WinInfo]) -> Option<&WinInfo> {
        let my_pid = std::process::id();
        windows
            .iter()
            .find(|w| w.pid == my_pid && w.title == "DroidNest")
    }

    /// Candidate emulator windows with their exe paths resolved.
    /// Matching: title OR process image name, any directory.
    fn candidates<'a>(
        windows: &'a [WinInfo],
    ) -> Vec<(&'a WinInfo, Option<String>)> {
        let mut images: Vec<(u32, Option<String>)> = Vec::new();
        let mut out = Vec::new();
        for win in windows {
            if win.pid == std::process::id() {
                continue;
            }
            let by_title = is_emulator_title(&win.title);
            // Only resolve the process image when it could matter:
            // title match (for the log) or a plausible window.
            let image = if by_title || win.visible {
                match images.iter().find(|(p, _)| *p == win.pid) {
                    Some((_, img)) => img.clone(),
                    None => {
                        let img = process_image(win.pid);
                        images.push((win.pid, img.clone()));
                        img
                    }
                }
            } else {
                None
            };
            let by_process = image
                .as_deref()
                .map(is_emulator_exe_name)
                .unwrap_or(false);
            if by_title || by_process {
                out.push((win, image));
            }
        }
        out
    }

    fn describe(win: &WinInfo, image: &Option<String>) -> String {
        let l = crate::i18n::log_strings();
        let exe = image
            .as_deref()
            .map(|s| s.to_string())
            .unwrap_or_else(|| l.exe_unreadable.clone());
        crate::i18n::log_fill(
            &crate::i18n::log_fill(
                &crate::i18n::log_fill(&l.window_desc, "title", &win.title),
                "pid",
                &win.pid.to_string(),
            ),
            "exe",
            &exe,
        )
    }

    pub fn sweep(
        _runtime_root: Option<&Path>,
        minimize: bool,
        place: Option<Option<(i32, i32)>>,
    ) -> SweepReport {
        let mut report = SweepReport::default();
        let windows = all_windows();

        for (win, image) in candidates(&windows) {
            let desc = describe(win, &image);
            report.seen.push(desc.clone());
            let iconic = unsafe { IsIconic(win.hwnd) } != 0;
            let is_main_emu = !win.title.contains("Extended Controls");

            // Escape hatch: minimized start, once per boot (caller).
            if minimize && is_main_emu && !iconic {
                unsafe { ShowWindow(win.hwnd, SW_MINIMIZE) };
                report.minimized = true;
                report.actions.push(crate::i18n::log_fill(&crate::i18n::log_strings().emu_minimized_log, "desc", &desc));
                continue;
            }
            if iconic {
                continue; // minimized rect is bogus; leave it alone
            }

            // 1) Topmost: clear whenever set, verify by reading back.
            unsafe {
                let ex = GetWindowLongPtrW(win.hwnd, GWL_EXSTYLE);
                if ex & WS_EX_TOPMOST != 0 {
                    SetWindowPos(
                        win.hwnd,
                        HWND_NOTOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                    let after = GetWindowLongPtrW(win.hwnd, GWL_EXSTYLE);
                    if after & WS_EX_TOPMOST != 0 {
                        report.actions.push(crate::i18n::log_fill(
                            &crate::i18n::log_strings().topmost_still,
                            "desc",
                            &desc,
                        ));
                    } else {
                        report.actions.push(crate::i18n::log_fill(
                            &crate::i18n::log_strings().topmost_cleared,
                            "desc",
                            &desc,
                        ));
                    }
                }
            }

            // 2) Position: initial placement first (saved spot
            //    clamped with the real window size, else centered),
            //    applied as soon as the main window appears; after
            //    that, clamp fully into the work area if partly
            //    off-screen, smallest move, z-order untouched.
            if let (Some(rect), Some(work)) =
                (window_rect(win.hwnd), work_area(win.hwnd))
            {
                let work_t = (work.left, work.top, work.right, work.bottom);
                let (x, y) = match (place, is_main_emu) {
                    (Some(saved), true) => {
                        report.placed = true;
                        match saved {
                            Some((sx, sy)) => clamp_rect(
                                work_t,
                                (sx, sy, sx + (rect.right - rect.left), sy + (rect.bottom - rect.top)),
                            ),
                            None => place_rect(
                                work_t,
                                rect.right - rect.left,
                                rect.bottom - rect.top,
                                None,
                            ),
                        }
                    }
                    _ => clamp_rect(
                        work_t,
                        (rect.left, rect.top, rect.right, rect.bottom),
                    ),
                };
                if x != rect.left || y != rect.top {
                    unsafe {
                        SetWindowPos(
                            win.hwnd,
                            0,
                            x,
                            y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                    report.actions.push(
                        crate::i18n::log_fill(
                            &crate::i18n::log_fill(
                                &crate::i18n::log_fill(
                                    &crate::i18n::log_fill(
                                        &crate::i18n::log_fill(
                                            &crate::i18n::log_strings().window_moved,
                                            "desc",
                                            &desc,
                                        ),
                                        "x1",
                                        &rect.left.to_string(),
                                    ),
                                    "y1",
                                    &rect.top.to_string(),
                                ),
                                "x2",
                                &x.to_string(),
                            ),
                            "y2",
                            &y.to_string(),
                        ),
                    );
                } else if is_main_emu {
                    // Fully inside the work area: this is where
                    // the user left it — report for persistence.
                    report.emu_pos = Some((rect.left, rect.top));
                }
            }
        }
        report
    }

    pub fn restore_emulator_window() {
        let windows = all_windows();
        for (win, _image) in candidates(&windows) {
            if win.title.contains("Extended Controls") {
                continue;
            }
            unsafe {
                if IsIconic(win.hwnd) != 0 {
                    ShowWindow(win.hwnd, SW_RESTORE);
                }
                BringWindowToTop(win.hwnd);
                SetForegroundWindow(win.hwnd);
            }
            break;
        }
    }

    pub fn set_main_window_border(r: u8, g: u8, b: u8, dark: bool) {
        let windows = all_windows();
        let Some(win) = main_window(&windows) else {
            return;
        };
        // COLORREF is 0x00BBGGRR.
        let color: u32 = (r as u32) | ((g as u32) << 8) | ((b as u32) << 16);
        let dark_mode: i32 = if dark { 1 } else { 0 };
        unsafe {
            // Best-effort: older Windows builds reject some of these.
            DwmSetWindowAttribute(
                win.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_mode as *const i32 as *const core::ffi::c_void,
                4,
            );
            for attr in [DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR] {
                DwmSetWindowAttribute(
                    win.hwnd,
                    attr,
                    &color as *const u32 as *const core::ffi::c_void,
                    4,
                );
            }
            let text: u32 = if dark { 0x00EC_EFF0 } else { 0x000B_0B0B };
            DwmSetWindowAttribute(
                win.hwnd,
                DWMWA_TEXT_COLOR,
                &text as *const u32 as *const core::ffi::c_void,
                4,
            );
        }
    }

    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    fn system_time() -> SystemTime {
        let mut st = SystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 12,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        unsafe { GetLocalTime(&mut st) };
        st
    }

    pub fn local_hour() -> u32 {
        system_time().hour as u32
    }

    pub fn local_clock() -> String {
        let st = system_time();
        format!("{:02}:{:02}:{:02}", st.hour, st.minute, st.second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_matcher() {
        let root = Some("D:\\DroidNest\\runtime");
        assert!(is_our_emulator_exe(
            "D:\\DroidNest\\runtime\\emulator\\emulator.exe",
            root
        ));
        assert!(is_our_emulator_exe(
            "D:/DroidNest/runtime/emulator/qemu/windows-x86_64/qemu-system-x86_64.exe",
            root
        ));
        // Same exe name, someone else's install: no match under root,
        // but the name matcher (what sweep uses) still matches.
        assert!(!is_our_emulator_exe(
            "C:\\Android\\sdk\\emulator\\emulator.exe",
            root
        ));
        assert!(is_emulator_exe_name(
            "C:\\Android\\sdk\\emulator\\emulator.exe"
        ));
        assert!(is_emulator_exe_name(
            "D:\\DroidNest\\resources\\runtime\\emulator\\qemu\\windows-x86_64\\qemu-system-x86_64.exe"
        ));
        assert!(!is_emulator_exe_name(
            "D:\\DroidNest\\runtime\\platform-tools\\adb.exe"
        ));
        // No runtime root: name alone.
        assert!(is_our_emulator_exe("C:\\x\\emulator.exe", None));
        // Root prefix must be a path boundary, not a substring.
        assert!(!is_our_emulator_exe(
            "D:\\DroidNest\\runtime2\\emulator.exe",
            root
        ));
    }

    #[test]
    fn title_matcher() {
        assert!(is_emulator_title("Android Emulator - droidnest:5554"));
        assert!(is_emulator_title("Android Emulator - windroid:5554"));
        assert!(is_emulator_title("Android Emulator - Pixel_8:5554"));
        assert!(is_emulator_title("Extended Controls - droidnest:5554"));
        assert!(!is_emulator_title("DroidNest"));
        assert!(!is_emulator_title(""));
    }

    #[test]
    fn clamp() {
        let work = (0, 0, 1920, 1040);
        // Half off the top (Sayyid's screenshot): pulled fully in.
        assert_eq!(clamp_rect(work, (700, -400, 1120, 400)), (700, 0));
        // Already inside: untouched.
        assert_eq!(clamp_rect(work, (100, 100, 520, 900)), (100, 100));
        // Off the right/bottom.
        assert_eq!(clamp_rect(work, (1800, 900, 2220, 1700)), (1500, 240));
        // Bigger than work area: top-left pinned.
        assert_eq!(clamp_rect(work, (-100, -100, 2300, 1200)), (0, 0));
        // Offset work area (second monitor).
        assert_eq!(
            clamp_rect((1920, 40, 3840, 1080), (2000, -200, 2420, 600)),
            (2000, 40)
        );
    }

    #[test]
    fn placement() {
        let work = (0, 0, 1920, 1040);
        // Right of main window when it fits.
        assert_eq!(
            place_rect(work, 420, 800, Some((100, 100, 1180, 840))),
            (1192, 120)
        );
        // Main window too far right: center instead.
        assert_eq!(
            place_rect(work, 420, 800, Some((800, 100, 1880, 840))),
            (750, 120)
        );
        // Window bigger than work area: clamped to top-left.
        assert_eq!(place_rect(work, 2400, 1200, None), (0, 0));
        // Offset work area (second monitor / taskbar).
        assert_eq!(place_rect((1920, 40, 3840, 1080), 400, 800, None), (2680, 160));
    }
}
