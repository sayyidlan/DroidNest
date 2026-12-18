//! Persistent app log: every UI log line is appended to
//! `%APPDATA%\DroidNest\droidnest.log` so diagnostics survive
//! closing the app (the in-UI log panel is memory-only and a
//! green-blocks report once died with the window). Rotates at
//! ~2 MB: current file becomes `droidnest.log.1`, fresh file
//! starts; only one generation is kept.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

const MAX_BYTES: u64 = 2 * 1024 * 1024;

static LOCK: Mutex<()> = Mutex::new(());

pub fn log_path() -> PathBuf {
    let dir = crate::settings::data_dir();
    let new = dir.join("droidnest.log");
    let old = dir.join("droidnest.log");
    if !new.exists() && old.is_file() {
        let _ = std::fs::rename(&old, &new);
        let old1 = dir.join("droidnest.log.1");
        if old1.is_file() {
            let _ = std::fs::rename(&old1, dir.join("droidnest.log.1"));
        }
    }
    new
}

/// Append one line (timestamped). Never panics, never blocks the
/// UI on error: logging failure must not break the app.
pub fn append(line: &str) {
    let _guard = LOCK.lock();
    append_to(&log_path(), line, MAX_BYTES);
}

fn append_to(path: &PathBuf, line: &str, max_bytes: u64) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Rotate before writing when the file is already oversized.
    if std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) >= max_bytes {
        let rotated = path.with_extension("log.1");
        let _ = std::fs::remove_file(&rotated);
        let _ = std::fs::rename(path, &rotated);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "[{}] {}", crate::platform::local_clock(), line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_and_rotate() {
        let dir = std::env::temp_dir().join("droidnest-applog-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("droidnest.log");
        append_to(&path, "camera_mode=1 -camera-back webcam0", 1024);
        append_to(&path, "second line", 1024);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("camera_mode=1"));
        assert!(text.contains("second line"));
        // Oversized file rotates to .log.1 and starts fresh.
        append_to(&path, &"x".repeat(2048), 1024);
        append_to(&path, "after rotate", 1024);
        let rotated = std::fs::read_to_string(dir.join("droidnest.log.1")).unwrap();
        assert!(rotated.contains("camera_mode=1"));
        let fresh = std::fs::read_to_string(&path).unwrap();
        assert!(fresh.contains("after rotate"));
        assert!(!fresh.contains("camera_mode=1"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
