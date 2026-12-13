//! Platform layer: every OS difference in one place.
//!
//! Windows is the original target; Linux and macOS share the Unix
//! side. Runtime layout is identical on all three
//! (`runtime/emulator/…`, `runtime/platform-tools/…`,
//! `runtime/system-images/…`) — only the binary names inside
//! differ (`emulator.exe` vs `emulator`), plus where user data
//! lives and how processes are listed/killed.

use std::path::PathBuf;

/// Executable suffix for bundled tools: ".exe" on Windows, "" else.
pub const EXE_SUFFIX: &str = if cfg!(windows) { ".exe" } else { "" };

pub fn emulator_name() -> String {
    format!("emulator{EXE_SUFFIX}")
}

pub fn adb_name() -> String {
    format!("adb{EXE_SUFFIX}")
}

pub fn qemu_img_name() -> String {
    format!("qemu-img{EXE_SUFFIX}")
}

pub fn resize2fs_name() -> String {
    format!("resize2fs{EXE_SUFFIX}")
}

/// Host OS key used in runtime package / download selection.
pub fn os_key() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

/// Android ABI matching this host: Apple Silicon and ARM Linux run
/// arm64-v8a images; x86_64 hosts run x86_64 images. (An x86_64
/// image under Rosetta/QEMU translation on Apple Silicon is
/// unusably slow and the emulator refuses it in practice.)
pub fn host_abi() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64-v8a"
    } else {
        "x86_64"
    }
}

pub fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var("USERPROFILE")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var("HOME")
                    .ok()
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
            })
    }
    #[cfg(not(windows))]
    {
        std::env::var("HOME")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    }
}

/// Rename `legacy` to `new` when only the legacy folder exists.
/// Returns the folder to actually use: `new` normally, `legacy`
/// when the rename failed (e.g. old emulator still holding files
/// open on Windows) so data is never stranded. Both existing:
/// new wins, legacy left untouched.
pub fn migrate_legacy_dir(new: PathBuf, legacy: PathBuf) -> PathBuf {
    if new.exists() || !legacy.exists() {
        return new;
    }
    if std::fs::rename(&legacy, &new).is_ok() {
        return new;
    }
    legacy
}

/// Per-user data dir (settings, AVD, logs, caches):
/// - Windows: `%APPDATA%\DroidNest` (legacy `%APPDATA%\DroidNest`
///   migrated in place on first run)
/// - macOS: `~/Library/Application Support/DroidNest`
/// - Linux: `$XDG_CONFIG_HOME/droidnest` or `~/.config/droidnest`
///   (legacy `windroid` migrated the same way)
pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.is_empty() {
                let base = PathBuf::from(appdata);
                return migrate_legacy_dir(base.join("DroidNest"), base.join("windroid"));
            }
        }
        let home = home_dir().unwrap_or_else(|| PathBuf::from("."));
        migrate_legacy_dir(home.join(".droidnest"), home.join(".windroid"))
    }
    #[cfg(target_os = "macos")]
    {
        let base = home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library")
            .join("Application Support");
        migrate_legacy_dir(base.join("DroidNest"), base.join("windroid"))
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                let base = PathBuf::from(xdg);
                return migrate_legacy_dir(base.join("droidnest"), base.join("windroid"));
            }
        }
        let base = home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".config");
        migrate_legacy_dir(base.join("droidnest"), base.join("windroid"))
    }
}

/// Shared folder: `~/DroidNestShared` on every OS
/// (`%USERPROFILE%\DroidNestShared` on Windows; legacy
/// `DroidNestShared` migrated in place).
pub fn shared_dir() -> PathBuf {
    match home_dir() {
        Some(home) => migrate_legacy_dir(
            home.join("DroidNestShared"),
            home.join("DroidNestShared"),
        ),
        None => data_dir().join("DroidNestShared"),
    }
}

/// Open a folder in the OS file manager.
pub fn open_folder(dir: &std::path::Path) {
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let program = "xdg-open";
    let _ = crate::procutil::hidden_command(std::path::Path::new(program))
        .arg(dir)
        .spawn();
}

/// A URL safe to hand to the OS opener: https only, plain DNS
/// host, no userinfo/port tricks, and no quote, control,
/// whitespace, backslash or shell metacharacters. `%` is only
/// allowed as a well-formed %XX escape (the prefilled GitHub
/// issue URL is percent-encoded) — a bare `%VAR%` is rejected.
pub fn valid_open_url(url: &str) -> bool {
    crate::download::validate_https_url(url, None).is_ok()
}

/// Open a URL in the default browser (no console window).
/// https URLs only; anything else is silently dropped rather
/// than handed to a shell. On Windows this uses ShellExecuteW
/// directly — never `cmd /C start`, whose argument parsing
/// would let `&`, `%VAR%` or a quote in a server-supplied URL
/// break out into command execution.
pub fn open_url(url: &str) {
    if !valid_open_url(url) {
        crate::applog::append("open_url: refused non-https or unsafe URL");
        return;
    }
    #[cfg(windows)]
    {
        // ShellExecuteW(hwnd, "open", url, NULL, NULL, SW_SHOWNORMAL)
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: *mut std::ffi::c_void,
                operation: *const u16,
                file: *const u16,
                parameters: *const u16,
                directory: *const u16,
                show_cmd: i32,
            ) -> isize;
        }
        let wide = |s: &str| -> Vec<u16> {
            s.encode_utf16().chain(std::iter::once(0)).collect()
        };
        let operation = wide("open");
        let file = wide(url);
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1, // SW_SHOWNORMAL
            );
        }
    }
    #[cfg(target_os = "macos")]
    let _ = crate::procutil::hidden_command(std::path::Path::new("open"))
        .arg(url)
        .spawn();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let _ = crate::procutil::hidden_command(std::path::Path::new("xdg-open"))
        .arg(url)
        .spawn();
}

/// A harmless instantly-exiting child, used as a placeholder
/// handle when adopting an already-running emulator.
pub fn dummy_child() -> std::io::Result<std::process::Child> {
    #[cfg(windows)]
    {
        crate::procutil::hidden_command(std::path::Path::new("cmd"))
            .args(["/C", "exit"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
    }
    #[cfg(not(windows))]
    {
        crate::procutil::hidden_command(std::path::Path::new("/bin/true"))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
    }
}

// ---- Local time (theme auto-switch + log timestamps) ----

#[cfg(unix)]
fn local_hms() -> (u32, u32, u32) {
    // libc localtime_r via FFI: no chrono dependency for three
    // numbers. struct tm layout is stable across glibc/musl/macOS
    // for the first fields we read (sec/min/hour at offsets 0/4/8).
    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        // Remaining fields differ (glibc: long + ptr; macOS:
        // long + ptr) — reserve generous space, never read them.
        _rest: [usize; 4],
    }
    extern "C" {
        fn time(t: *mut i64) -> i64;
        fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    }
    unsafe {
        let now = time(std::ptr::null_mut());
        let mut tm = Tm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 12,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            _rest: [0; 4],
        };
        if localtime_r(&now, &mut tm).is_null() {
            return (12, 0, 0);
        }
        (
            tm.tm_hour.clamp(0, 23) as u32,
            tm.tm_min.clamp(0, 59) as u32,
            tm.tm_sec.clamp(0, 60) as u32,
        )
    }
}

pub fn local_hour() -> u32 {
    #[cfg(windows)]
    {
        crate::winfix::local_hour()
    }
    #[cfg(unix)]
    {
        local_hms().0
    }
}

pub fn local_clock() -> String {
    #[cfg(windows)]
    {
        crate::winfix::local_clock()
    }
    #[cfg(unix)]
    {
        let (h, m, s) = local_hms();
        format!("{h:02}:{m:02}:{s:02}")
    }
}

/// Make a file executable (Unix: chmod +x; Windows: no-op).
/// Zip extraction does not always preserve Unix modes, and a
/// runtime unpacked without +x cannot spawn at all.
#[cfg_attr(windows, allow(dead_code))]
pub fn make_executable(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(perms.mode() | 0o755);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_dirs() {
        assert!(emulator_name().starts_with("emulator"));
        assert!(adb_name().starts_with("adb"));
        #[cfg(windows)]
        assert_eq!(emulator_name(), "emulator.exe");
        #[cfg(not(windows))]
        assert_eq!(emulator_name(), "emulator");
        assert!(data_dir().to_string_lossy().to_lowercase().contains("droidnest"));
        assert!(["windows", "macos", "linux"].contains(&os_key()));
        assert!(["x86_64", "arm64-v8a"].contains(&host_abi()));
        // Legacy dir migration: rename, new-wins, missing.
        let base = std::env::temp_dir().join("droidnest-migrate-test");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("windroid")).unwrap();
        std::fs::write(base.join("windroid").join("keep.txt"), "x").unwrap();
        let got = migrate_legacy_dir(base.join("DroidNest"), base.join("windroid"));
        assert_eq!(got, base.join("DroidNest"));
        assert!(base.join("DroidNest").join("keep.txt").is_file());
        assert!(!base.join("windroid").exists());
        let _ = std::fs::remove_dir_all(&base);
        // open_url validation: https only, no shell bait.
        assert!(valid_open_url("https://github.com/sayyidlan/DroidNest/releases"));
        assert!(valid_open_url(
            "https://github.com/sayyidlan/DroidNest/issues/new?title=a%20b&body=c%0Ad"
        ));
        for bad in [
            "http://github.com/",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "https://github.com/%PATH%",
            "https://github.com/\" & calc & \"",
            "https://github.com/a b",
            "https://user@github.com/",
            "https://github.com:8443/",
        ] {
            assert!(!valid_open_url(bad), "{bad}");
        }
        let clock = local_clock();
        assert_eq!(clock.len(), 8, "{clock}");
        assert!(local_hour() < 24);
    }
}
