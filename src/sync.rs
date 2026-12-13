//! Clipboard sync, notification forwarding, backup/restore,
//! Clash/mihomo proxy link, gamepad, location simulation and
//! screen recording. All best-effort over adb / emulator console:
//! Android restricts clipboard reads for background/shell apps on
//! some images, so clipboard uses `cmd clipboard` when present
//! and reports failure honestly instead of faking success.

use crate::adb::Adb;
use crate::i18n::Lang;
use crate::procutil;
use crate::rtl;
use crate::runtime::Runtime;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

// ---------- host clipboard (no extra crates) ----------

fn run_text(program: &Path, args: &[&str], stdin: Option<&str>) -> Option<String> {
    let mut cmd = procutil::hidden_command(program);
    cmd.args(args)
        .stdin(if stdin.is_some() {
            std::process::Stdio::piped()
        } else {
            std::process::Stdio::null()
        })
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let mut child = cmd.spawn().ok()?;
    if let Some(text) = stdin {
        if let Some(mut si) = child.stdin.take() {
            let _ = si.write_all(text.as_bytes());
        }
    }
    let out = child.wait_with_output().ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

pub fn host_clipboard_get() -> Option<String> {
    #[cfg(windows)]
    {
        run_text(
            Path::new("powershell"),
            &["-NoProfile", "-Command", "Get-Clipboard -Raw"],
            None,
        )
    }
    #[cfg(target_os = "macos")]
    {
        run_text(Path::new("pbpaste"), &[], None)
    }
    #[cfg(target_os = "linux")]
    {
        run_text(Path::new("wl-paste"), &["--no-newline"], None)
            .or_else(|| run_text(Path::new("xclip"), &["-selection", "clipboard", "-o"], None))
            .or_else(|| run_text(Path::new("xsel"), &["--clipboard", "--output"], None))
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        None
    }
}

pub fn host_clipboard_set(text: &str) -> bool {
    #[cfg(windows)]
    {
        // Via stdin to avoid quoting/escaping user text.
        run_text(
            Path::new("powershell"),
            &[
                "-NoProfile",
                "-Command",
                "$t=[Console]::In.ReadToEnd(); Set-Clipboard -Value $t",
            ],
            Some(text),
        )
        .is_some()
    }
    #[cfg(target_os = "macos")]
    {
        run_text(Path::new("pbcopy"), &[], Some(text)).is_some()
    }
    #[cfg(target_os = "linux")]
    {
        run_text(Path::new("wl-copy"), &[], Some(text)).is_some()
            || run_text(
                Path::new("xclip"),
                &["-selection", "clipboard", "-i"],
                Some(text),
            )
            .is_some()
            || run_text(Path::new("xsel"), &["--clipboard", "--input"], Some(text)).is_some()
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = text;
        false
    }
}

// ---------- Android clipboard via adb ----------

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn android_clipboard_get(rt: &Runtime) -> Option<String> {
    let adb = Adb::new(rt);
    let out = adb
        .shell(&["cmd", "clipboard", "get"], Duration::from_secs(8))
        .ok()?;
    parse_clipboard_get(&out)
}

pub fn parse_clipboard_get(out: &str) -> Option<String> {
    let t = out.trim();
    if t.is_empty()
        || t.contains("Unknown command")
        || t.contains("No shell command")
        || t.contains("Exception")
        || t.contains("error:")
    {
        return None;
    }
    // Some images print a label line before the payload.
    let body = t
        .strip_prefix("Clipboard:")
        .map(|s| s.trim())
        .unwrap_or(t);
    if body.is_empty() || body == "null" {
        None
    } else {
        Some(body.to_string())
    }
}

pub fn android_clipboard_set(rt: &Runtime, text: &str) -> bool {
    let adb = Adb::new(rt);
    // Single shell string so quoting survives adb.
    let cmd = format!("cmd clipboard set -t text/plain -- {}", shell_quote(text));
    match adb.shell(&[&cmd], Duration::from_secs(8)) {
        Ok(out) => {
            !out.contains("Unknown command")
                && !out.contains("No shell command")
                && !out.contains("Exception")
        }
        Err(_) => false,
    }
}

// ---------- notifications ----------

#[derive(Clone, Debug, PartialEq)]
pub struct Notif {
    pub key: String,
    pub package: String,
    pub title: String,
    pub text: String,
}

/// Parse `dumpsys notification --noredact` records. Tolerant:
/// fields vary by Android version, missing title/text is fine.
pub fn parse_notifications(dump: &str) -> Vec<Notif> {
    let mut out = Vec::new();
    let mut cur: Option<Notif> = None;
    for line in dump.lines() {
        let l = line.trim();
        if l.starts_with("NotificationRecord(") {
            if let Some(n) = cur.take() {
                if !n.title.is_empty() || !n.text.is_empty() {
                    out.push(n);
                }
            }
            let pkg = extract_after(l, "pkg=").unwrap_or_default();
            let key = extract_after(l, "key=").unwrap_or_else(|| pkg.clone());
            cur = Some(Notif {
                key,
                package: pkg,
                title: String::new(),
                text: String::new(),
            });
        } else if let Some(n) = cur.as_mut() {
            if let Some(v) = extra_value(l, "android.title") {
                n.title = v;
            } else if let Some(v) = extra_value(l, "android.text") {
                if n.text.is_empty() {
                    n.text = v;
                }
            } else if let Some(v) = extra_value(l, "android.bigText") {
                n.text = v;
            }
        }
    }
    if let Some(n) = cur.take() {
        if !n.title.is_empty() || !n.text.is_empty() {
            out.push(n);
        }
    }
    out
}

fn extract_after(s: &str, needle: &str) -> Option<String> {
    let rest = s.split(needle).nth(1)?;
    let end = rest
        .find(|c: char| c == ' ' || c == ')' || c == ',')
        .unwrap_or(rest.len());
    Some(rest[..end].trim_matches('"').to_string())
}

fn extra_value(line: &str, name: &str) -> Option<String> {
    // android.title=String (Hello)  /  android.title=Hello
    let rest = line.split(&format!("{name}=")).nth(1)?.trim();
    let rest = rest
        .strip_prefix("String (")
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(rest);
    let v = rest.trim().trim_matches('"');
    if v.is_empty() || v == "null" {
        None
    } else {
        Some(v.to_string())
    }
}

pub fn fetch_notifications(rt: &Runtime) -> Vec<Notif> {
    let adb = Adb::new(rt);
    match adb.shell(
        &["dumpsys", "notification", "--noredact"],
        Duration::from_secs(15),
    ) {
        Ok(dump) => parse_notifications(&dump),
        Err(_) => Vec::new(),
    }
}

/// Best-effort host system notification. No console window.
pub fn host_notify(title: &str, body: &str) {
    #[cfg(target_os = "linux")]
    {
        let _ = run_text(Path::new("notify-send"), &["-a", "DroidNest", title, body], None);
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "display notification {} with title {}",
            applescript_quote(body),
            applescript_quote(title)
        );
        let _ = run_text(Path::new("osascript"), &["-e", &script], None);
    }
    #[cfg(windows)]
    {
        // Balloon tip via NotifyIcon; text passed on stdin lines
        // to avoid PowerShell quoting of notification content.
        let script = "$l=[Console]::In.ReadToEnd() -split \"`n\",2; \
            Add-Type -AssemblyName System.Windows.Forms; \
            $n=New-Object System.Windows.Forms.NotifyIcon; \
            $n.Icon=[System.Drawing.SystemIcons]::Information; $n.Visible=$true; \
            $n.ShowBalloonTip(5000,$l[0],$l[1],[System.Windows.Forms.ToolTipIcon]::Info); \
            Start-Sleep -Seconds 6; $n.Dispose()";
        let payload = format!(
            "{}\n{}",
            title.replace(['\n', '\r'], " "),
            body.replace(['\n', '\r'], " ")
        );
        std::thread::spawn(move || {
            let _ = run_text(
                Path::new("powershell"),
                &["-NoProfile", "-WindowStyle", "Hidden", "-Command", script],
                Some(&payload),
            );
        });
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = (title, body);
    }
}

#[cfg(target_os = "macos")]
fn applescript_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

// ---------- proxy (Clash / mihomo link) ----------

pub const PROXY_PORTS: [u16; 10] = [7890, 7891, 10809, 10808, 20171, 33210, 6152, 1080, 8080, 8888];

pub fn detect_proxy_port() -> Option<u16> {
    for port in PROXY_PORTS {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        if std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok() {
            return Some(port);
        }
    }
    None
}

/// Host loopback as seen from inside the emulator.
pub fn android_proxy_host(host: &str) -> String {
    match host.trim() {
        "127.0.0.1" | "localhost" | "::1" | "" => "10.0.2.2".to_string(),
        other => other.to_string(),
    }
}

pub fn apply_proxy(rt: &Runtime, host: &str, port: u16) -> Result<String, String> {
    if port == 0 {
        return Err("port 0".into());
    }
    let addr = format!("{}:{}", android_proxy_host(host), port);
    let adb = Adb::new(rt);
    adb.shell(
        &["settings", "put", "global", "http_proxy", &addr],
        Duration::from_secs(10),
    )?;
    let _ = adb.shell(
        &["settings", "put", "global", "https_proxy", &addr],
        Duration::from_secs(10),
    );
    Ok(addr)
}

pub fn clear_proxy(rt: &Runtime) -> Result<(), String> {
    let adb = Adb::new(rt);
    // :0 is the documented "no proxy" value; delete as well.
    let _ = adb.shell(
        &["settings", "put", "global", "http_proxy", ":0"],
        Duration::from_secs(10),
    );
    adb.shell(
        &["settings", "delete", "global", "http_proxy"],
        Duration::from_secs(10),
    )?;
    let _ = adb.shell(
        &["settings", "delete", "global", "https_proxy"],
        Duration::from_secs(10),
    );
    Ok(())
}

// ---------- gamepad ----------

/// Host gamepads we can see without extra crates.
pub fn detect_gamepads() -> Vec<String> {
    let mut names = Vec::new();
    #[cfg(target_os = "linux")]
    {
        if let Ok(rd) = std::fs::read_dir("/dev/input") {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with("js") {
                    names.push(format!("/dev/input/{n}"));
                }
            }
        }
        if let Ok(text) = std::fs::read_to_string("/proc/bus/input/devices") {
            for block in text.split("\n\n") {
                let lower = block.to_lowercase();
                if lower.contains("gamepad") || lower.contains("xbox") || lower.contains("controller") {
                    if let Some(line) = block.lines().find(|l| l.starts_with("N: Name=")) {
                        names.push(line.trim_start_matches("N: Name=").trim_matches('"').to_string());
                    }
                }
            }
        }
    }
    #[cfg(windows)]
    {
        if let Some(out) = run_text(
            Path::new("powershell"),
            &[
                "-NoProfile",
                "-Command",
                "Get-PnpDevice -Class HIDClass -Status OK | Where-Object { $_.FriendlyName -match 'gamepad|xbox|controller' } | Select-Object -ExpandProperty FriendlyName",
            ],
            None,
        ) {
            for line in out.lines() {
                let l = line.trim();
                if !l.is_empty() {
                    names.push(l.to_string());
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(out) = run_text(Path::new("system_profiler"), &["SPUSBDataType"], None) {
            for line in out.lines() {
                let l = line.trim().trim_end_matches(':');
                let lower = l.to_lowercase();
                if lower.contains("gamepad") || lower.contains("xbox") || lower.contains("controller") {
                    names.push(l.to_string());
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

// ---------- location simulation (emulator console) ----------

pub const LOCATION_PRESETS: [(&str, f64, f64); 6] = [
    ("Beijing", 39.9042, 116.4074),
    ("Shanghai", 31.2304, 121.4737),
    ("Berlin", 52.5200, 13.4050),
    ("London", 51.5074, -0.1278),
    ("New York", 40.7128, -74.0060),
    ("Tokyo", 35.6762, 139.6503),
];

pub fn valid_lat_lon(lat: f64, lon: f64) -> bool {
    (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)
}

/// `geo fix <lon> <lat>` over the emulator console (telnet 5554,
/// auth token from ~/.emulator_console_auth_token when present).
pub fn geo_fix(lat: f64, lon: f64) -> Result<(), String> {
    if !valid_lat_lon(lat, lon) {
        return Err(format!("invalid lat/lon {lat},{lon}"));
    }
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], crate::runtime::EMULATOR_PORT));
    let mut stream = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    let mut buf = [0u8; 4096];
    let _ = stream.read(&mut buf); // banner / auth prompt
    if let Some(home) = crate::platform::home_dir() {
        if let Ok(token) = std::fs::read_to_string(home.join(".emulator_console_auth_token")) {
            let token = token.trim();
            if !token.is_empty() {
                stream
                    .write_all(format!("auth {token}\r\n").as_bytes())
                    .map_err(|e| e.to_string())?;
                let _ = stream.read(&mut buf);
            }
        }
    }
    stream
        .write_all(format!("geo fix {lon} {lat}\r\n").as_bytes())
        .map_err(|e| e.to_string())?;
    let n = stream.read(&mut buf).unwrap_or(0);
    let reply = String::from_utf8_lossy(&buf[..n]).to_string();
    let _ = stream.write_all(b"quit\r\n");
    if reply.contains("KO") {
        Err(reply.trim().to_string())
    } else {
        Ok(())
    }
}

// ---------- screen recording ----------

pub const RECORD_REMOTE: &str = "/sdcard/droidnest-record.mp4";

pub fn recordings_dir() -> PathBuf {
    let dir = crate::settings::data_dir().join("recordings");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn record_start(rt: &Runtime) -> Result<(), String> {
    let adb = Adb::new(rt);
    // screenrecord caps at 180s; UI stops/pulls before that.
    let cmd = format!("nohup screenrecord --time-limit 175 {RECORD_REMOTE} >/dev/null 2>&1 &");
    adb.shell(&[&cmd], Duration::from_secs(10))?;
    Ok(())
}

pub fn record_stop_pull(rt: &Runtime) -> Result<PathBuf, String> {
    let adb = Adb::new(rt);
    // SIGINT lets screenrecord finalize the mp4 moov atom.
    let _ = adb.shell(
        &["killall", "-INT", "screenrecord"],
        Duration::from_secs(10),
    );
    std::thread::sleep(Duration::from_millis(1200));
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest = recordings_dir().join(format!("droidnest-{stamp}.mp4"));
    adb.run(
        &["pull", RECORD_REMOTE, &dest.display().to_string()],
        Duration::from_secs(60),
    )?;
    if dest.metadata().map(|m| m.len()).unwrap_or(0) == 0 {
        return Err("recording file empty".into());
    }
    Ok(dest)
}

// ---------- backup / restore ----------

pub fn backup_export(rt: &Runtime, dest: &Path) -> Result<PathBuf, String> {
    let avd = rt.avd_dir();
    let userdata = avd.join("userdata-qemu.img");
    if !userdata.is_file() {
        return Err("userdata-qemu.img not found (boot Android once first)".into());
    }
    let file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let manifest = serde_json::json!({
        "app": "DroidNest",
        "kind": "backup",
        "version": env!("CARGO_PKG_VERSION"),
        "avd": crate::runtime::AVD_NAME,
    })
    .to_string();
    zip.start_file("manifest.json", opts).map_err(|e| e.to_string())?;
    zip.write_all(manifest.as_bytes()).map_err(|e| e.to_string())?;
    for (name, path) in [
        ("rust-settings.json", crate::settings::data_dir().join("rust-settings.json")),
        ("config.ini", avd.join("config.ini")),
        ("userdata-qemu.img", userdata),
    ] {
        if path.is_file() {
            zip.start_file(name, opts).map_err(|e| e.to_string())?;
            let mut f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, &mut zip).map_err(|e| e.to_string())?;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(dest.to_path_buf())
}

pub fn backup_import(rt: &Runtime, src: &Path) -> Result<(), String> {
    let file = std::fs::File::open(src).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    // Validate manifest + userdata present before touching anything.
    {
        let mut m = zip
            .by_name("manifest.json")
            .map_err(|_| "not a DroidNest backup (no manifest.json)".to_string())?;
        let mut text = String::new();
        m.read_to_string(&mut text).map_err(|e| e.to_string())?;
        if !text.contains("\"DroidNest\"") {
            return Err("not a DroidNest backup".into());
        }
    }
    if zip.by_name("userdata-qemu.img").is_err() {
        return Err("backup has no userdata-qemu.img".into());
    }
    let avd = rt.avd_dir();
    std::fs::create_dir_all(&avd).map_err(|e| e.to_string())?;
    // Keep the current userdata as .bak so restore is undoable.
    let current = avd.join("userdata-qemu.img");
    if current.is_file() {
        let bak = avd.join("userdata-qemu.img.bak");
        let _ = std::fs::remove_file(&bak);
        std::fs::rename(&current, &bak).map_err(|e| e.to_string())?;
    }
    // Snapshots no longer match restored userdata.
    let _ = std::fs::remove_dir_all(avd.join("snapshots"));
    let _ = std::fs::remove_file(avd.join("rust-snapshot.key"));
    for (name, dest) in [
        ("userdata-qemu.img", current),
        ("config.ini", avd.join("config.ini")),
        (
            "rust-settings.json",
            crate::settings::data_dir().join("rust-settings.json"),
        ),
    ] {
        if let Ok(mut entry) = zip.by_name(name) {
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut out = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_parse() {
        assert_eq!(parse_clipboard_get("hello\n").as_deref(), Some("hello"));
        assert_eq!(parse_clipboard_get("Unknown command: get"), None);
        assert_eq!(parse_clipboard_get(""), None);
        assert_eq!(parse_clipboard_get("null"), None);
    }

    #[test]
    fn notifications_parse() {
        let dump = "NotificationRecord(0x1: pkg=com.example.chat user=UserHandle{0} id=1 key=0|com.example.chat|1|null|1000)\n  extras={\n    android.title=String (Alice)\n    android.text=String (hi there)\n  }\nNotificationRecord(0x2: pkg=android user=UserHandle{0} id=2 key=k2)\n    android.title=String (System)\n";
        let n = parse_notifications(dump);
        assert_eq!(n.len(), 2);
        assert_eq!(n[0].package, "com.example.chat");
        assert_eq!(n[0].title, "Alice");
        assert_eq!(n[0].text, "hi there");
        assert_eq!(n[1].title, "System");
    }

    #[test]
    fn proxy_host_mapping() {
        assert_eq!(android_proxy_host("127.0.0.1"), "10.0.2.2");
        assert_eq!(android_proxy_host("localhost"), "10.0.2.2");
        assert_eq!(android_proxy_host("192.168.1.5"), "192.168.1.5");
    }

    #[test]
    fn lat_lon_validation() {
        assert!(valid_lat_lon(39.9, 116.4));
        assert!(!valid_lat_lon(91.0, 0.0));
        assert!(!valid_lat_lon(0.0, 181.0));
    }

    #[test]
    fn backup_roundtrip() {
        let dir = std::env::temp_dir().join(format!("droidnest-backup-test-{}", std::process::id()));
        let avd_home = dir.join("avd");
        let avd = avd_home.join("droidnest.avd");
        std::fs::create_dir_all(&avd).unwrap();
        std::fs::write(avd.join("userdata-qemu.img"), b"fake-userdata").unwrap();
        std::fs::write(avd.join("config.ini"), b"hw.ramSize=4096\n").unwrap();
        let rt = Runtime {
            root: dir.clone(),
            emulator_exe: dir.join("emulator"),
            adb_exe: dir.join("adb"),
            sys_img_root: dir.clone(),
            image: crate::runtime::ImageChoice {
                api: "34".into(),
                tag: "google_apis_playstore".into(),
                abi: "x86_64".into(),
                dir: dir.clone(),
                play: true,
            },
            avd_home,
        };
        let zip_path = dir.join("backup.zip");
        backup_export(&rt, &zip_path).unwrap();
        std::fs::write(avd.join("userdata-qemu.img"), b"changed").unwrap();
        backup_import(&rt, &zip_path).unwrap();
        assert_eq!(
            std::fs::read(avd.join("userdata-qemu.img")).unwrap(),
            b"fake-userdata"
        );
        assert_eq!(
            std::fs::read(avd.join("userdata-qemu.img.bak")).unwrap(),
            b"changed"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ---------- strings (15 languages) ----------

pub struct SyncStrings {
    pub clipboard: String,
    pub clipboard_desc: String,
    pub notifications: String,
    pub notifications_desc: String,
    pub proxy: String,
    pub proxy_desc: String,
    pub proxy_detect: String,
    pub proxy_apply: String,
    pub proxy_off: String,
    pub proxy_found: String,
    pub proxy_none: String,
    pub proxy_applied: String,
    pub proxy_disabled: String,
    pub backup: String,
    pub backup_desc: String,
    pub backup_export: String,
    pub backup_import: String,
    pub backup_confirm_export: String,
    pub backup_confirm_import: String,
    pub backup_done: String,
    pub backup_failed: String,
    pub backup_need_stop: String,
    pub confirm: String,
    pub cancel: String,
    pub gamepad: String,
    pub gamepad_desc: String,
    pub gamepad_found: String,
    pub gamepad_none: String,
    pub location: String,
    pub location_desc: String,
    pub location_apply: String,
    pub location_applied: String,
    pub record: String,
    pub record_desc: String,
    pub record_start: String,
    pub record_stop: String,
    pub record_saved: String,
    pub record_failed: String,
    pub recording: String,
    pub sync_failed: String,
}
pub fn strings(lang: Lang) -> SyncStrings {
    let r: [&str; 40] = match lang {
        Lang::En => ["Clipboard sync", "Two-way text clipboard between this computer and Android while it runs.", "Notifications", "Forward Android notifications here and to system notifications.", "Proxy (Clash)", "Link Android to a local Clash/mihomo proxy. Host 127.0.0.1 becomes 10.0.2.2 inside Android.", "Detect Clash", "Apply to Android", "Turn off", "Clash found on port {port}", "No local proxy found", "Proxy applied: {addr}", "Proxy off", "Backup / restore", "Export Android data + settings to a zip, or restore from one. Android must be stopped.", "Export backup", "Import backup", "Export backup now? Android data and settings go into one zip.", "Restore this backup? Current Android data is kept as .bak.", "Backup saved: {path}", "Backup failed: {error}", "Stop Android first", "Confirm", "Cancel", "Gamepad", "Pass host gamepads to Android. Takes effect on next start.", "Gamepad: {name}", "No gamepad detected", "Location simulation", "Send a GPS fix to Android (geo fix).", "Apply location", "Location sent", "Screen recording", "Record the Android screen to an mp4 on this computer (max ~175s).", "Start recording", "Stop and save", "Recording saved: {path}", "Recording failed: {error}", "Recording…", "Failed: {error}"],
        Lang::Zh => ["剪贴板同步", "安卓运行时和电脑双向同步文本剪贴板", "通知同步", "安卓通知转发到这里和系统通知", "代理（Clash）", "安卓连本机 Clash/mihomo 代理 本机 127.0.0.1 在安卓里是 10.0.2.2", "检测 Clash", "应用到安卓", "关闭代理", "检测到 Clash 端口 {port}", "没检测到本机代理", "代理已应用 {addr}", "代理已关", "备份 / 恢复", "安卓数据加设置导出 zip 或从 zip 恢复 安卓须先停止", "导出备份", "导入备份", "现在导出备份吗 安卓数据和设置打成一个 zip", "恢复这个备份吗 当前安卓数据会留作 .bak", "备份已保存 {path}", "备份失败 {error}", "先停止安卓", "确认", "取消", "手柄", "把电脑手柄传给安卓 下次启动生效", "手柄 {name}", "没检测到手柄", "定位模拟", "给安卓发 GPS 定位 geo fix", "应用定位", "定位已发", "录屏", "录安卓屏幕成 mp4 存电脑 最长约 175 秒", "开始录屏", "停止并保存", "录屏已保存 {path}", "录屏失败 {error}", "录屏中…", "失败 {error}"],
        Lang::De => ["Zwischenablage", "Text-Zwischenablage zwischen Computer und Android synchronisieren.", "Benachrichtigungen", "Android-Benachrichtigungen hier und als Systemmeldung zeigen.", "Proxy (Clash)", "Android mit lokalem Clash/mihomo-Proxy verbinden. 127.0.0.1 wird zu 10.0.2.2.", "Clash erkennen", "Auf Android anwenden", "Ausschalten", "Clash auf Port {port} gefunden", "Kein lokaler Proxy gefunden", "Proxy aktiv: {addr}", "Proxy aus", "Sichern / Wiederherstellen", "Android-Daten + Einstellungen als Zip exportieren oder wiederherstellen. Android muss gestoppt sein.", "Backup exportieren", "Backup importieren", "Backup jetzt exportieren? Daten und Einstellungen in ein Zip.", "Dieses Backup wiederherstellen? Aktuelle Daten bleiben als .bak.", "Backup gespeichert: {path}", "Backup fehlgeschlagen: {error}", "Android zuerst stoppen", "Bestätigen", "Abbrechen", "Gamepad", "Gamepads an Android durchreichen. Wirkt beim nächsten Start.", "Gamepad: {name}", "Kein Gamepad gefunden", "Standort-Simulation", "GPS-Position an Android senden (geo fix).", "Standort anwenden", "Standort gesendet", "Bildschirmaufnahme", "Android-Bildschirm als mp4 aufnehmen (max. ca. 175 s).", "Aufnahme starten", "Stoppen und speichern", "Aufnahme gespeichert: {path}", "Aufnahme fehlgeschlagen: {error}", "Aufnahme läuft…", "Fehlgeschlagen: {error}"],
        Lang::Es => ["Portapapeles", "Sincroniza el portapapeles de texto entre el ordenador y Android.", "Notificaciones", "Muestra las notificaciones de Android aquí y en el sistema.", "Proxy (Clash)", "Conecta Android a un proxy local Clash/mihomo. 127.0.0.1 pasa a 10.0.2.2.", "Detectar Clash", "Aplicar a Android", "Apagar", "Clash encontrado en el puerto {port}", "No se encontró proxy local", "Proxy aplicado: {addr}", "Proxy apagado", "Copia / restaurar", "Exporta datos + ajustes de Android a un zip o restaura. Android debe estar detenido.", "Exportar copia", "Importar copia", "¿Exportar ahora? Datos y ajustes en un zip.", "¿Restaurar esta copia? Los datos actuales quedan como .bak.", "Copia guardada: {path}", "Copia fallida: {error}", "Detén Android primero", "Confirmar", "Cancelar", "Mando", "Pasa los mandos a Android. Efecto al próximo inicio.", "Mando: {name}", "No se detectó mando", "Ubicación simulada", "Envía una posición GPS a Android (geo fix).", "Aplicar ubicación", "Ubicación enviada", "Grabación de pantalla", "Graba la pantalla de Android en mp4 (máx. ~175 s).", "Iniciar grabación", "Detener y guardar", "Grabación guardada: {path}", "Grabación fallida: {error}", "Grabando…", "Falló: {error}"],
        Lang::Fr => ["Presse-papiers", "Synchronise le presse-papiers texte entre l'ordinateur et Android.", "Notifications", "Affiche les notifications Android ici et dans le système.", "Proxy (Clash)", "Relie Android à un proxy local Clash/mihomo. 127.0.0.1 devient 10.0.2.2.", "Détecter Clash", "Appliquer à Android", "Désactiver", "Clash trouvé sur le port {port}", "Aucun proxy local trouvé", "Proxy appliqué : {addr}", "Proxy désactivé", "Sauvegarde / restauration", "Exporte données + réglages Android en zip ou restaure. Android doit être arrêté.", "Exporter", "Importer", "Exporter maintenant ? Données et réglages dans un zip.", "Restaurer cette sauvegarde ? Les données actuelles restent en .bak.", "Sauvegarde : {path}", "Échec : {error}", "Arrêtez Android d'abord", "Confirmer", "Annuler", "Manette", "Transmet les manettes à Android. Effet au prochain démarrage.", "Manette : {name}", "Aucune manette détectée", "Position simulée", "Envoie une position GPS à Android (geo fix).", "Appliquer la position", "Position envoyée", "Enregistrement d'écran", "Enregistre l'écran Android en mp4 (max ~175 s).", "Démarrer", "Arrêter et enregistrer", "Enregistrement : {path}", "Échec d'enregistrement : {error}", "Enregistrement…", "Échec : {error}"],
        Lang::Pt => ["Área de transferência", "Sincroniza texto entre o computador e o Android.", "Notificações", "Mostra notificações do Android aqui e no sistema.", "Proxy (Clash)", "Liga o Android a um proxy local Clash/mihomo. 127.0.0.1 vira 10.0.2.2.", "Detetar Clash", "Aplicar ao Android", "Desligar", "Clash na porta {port}", "Nenhum proxy local encontrado", "Proxy aplicado: {addr}", "Proxy desligado", "Cópia / restaurar", "Exporta dados + definições do Android para zip ou restaura. Android deve estar parado.", "Exportar cópia", "Importar cópia", "Exportar agora? Dados e definições num zip.", "Restaurar esta cópia? Dados atuais ficam como .bak.", "Cópia guardada: {path}", "Cópia falhou: {error}", "Pare o Android primeiro", "Confirmar", "Cancelar", "Comando", "Passa comandos para o Android. Efeito no próximo arranque.", "Comando: {name}", "Nenhum comando detetado", "Localização simulada", "Envia posição GPS ao Android (geo fix).", "Aplicar localização", "Localização enviada", "Gravação de ecrã", "Grava o ecrã Android em mp4 (máx. ~175 s).", "Iniciar gravação", "Parar e guardar", "Gravação guardada: {path}", "Gravação falhou: {error}", "A gravar…", "Falhou: {error}"],
        Lang::Ru => ["Буфер обмена", "Синхронизация текстового буфера между компьютером и Android.", "Уведомления", "Показывать уведомления Android здесь и в системе.", "Прокси (Clash)", "Подключить Android к локальному Clash/mihomo. 127.0.0.1 станет 10.0.2.2.", "Найти Clash", "Применить к Android", "Выключить", "Clash найден на порту {port}", "Локальный прокси не найден", "Прокси применён: {addr}", "Прокси выключен", "Резервная копия", "Экспорт данных + настроек Android в zip или восстановление. Android должен быть остановлен.", "Экспорт", "Импорт", "Экспортировать сейчас? Данные и настройки в один zip.", "Восстановить эту копию? Текущие данные останутся как .bak.", "Копия сохранена: {path}", "Ошибка копии: {error}", "Сначала остановите Android", "Подтвердить", "Отмена", "Геймпад", "Передавать геймпады в Android. Сработает при следующем запуске.", "Геймпад: {name}", "Геймпад не найден", "Симуляция геопозиции", "Отправить GPS-позицию в Android (geo fix).", "Применить позицию", "Позиция отправлена", "Запись экрана", "Записать экран Android в mp4 (макс. ~175 с).", "Начать запись", "Стоп и сохранить", "Запись сохранена: {path}", "Ошибка записи: {error}", "Идёт запись…", "Ошибка: {error}"],
        Lang::It => ["Appunti", "Sincronizza gli appunti di testo tra computer e Android.", "Notifiche", "Mostra le notifiche Android qui e nel sistema.", "Proxy (Clash)", "Collega Android a un proxy locale Clash/mihomo. 127.0.0.1 diventa 10.0.2.2.", "Rileva Clash", "Applica ad Android", "Disattiva", "Clash trovato sulla porta {port}", "Nessun proxy locale trovato", "Proxy applicato: {addr}", "Proxy disattivato", "Backup / ripristino", "Esporta dati + impostazioni Android in zip o ripristina. Android deve essere fermo.", "Esporta backup", "Importa backup", "Esportare ora? Dati e impostazioni in uno zip.", "Ripristinare questo backup? I dati attuali restano come .bak.", "Backup salvato: {path}", "Backup fallito: {error}", "Ferma prima Android", "Conferma", "Annulla", "Gamepad", "Passa i gamepad ad Android. Effetto al prossimo avvio.", "Gamepad: {name}", "Nessun gamepad rilevato", "Posizione simulata", "Invia una posizione GPS ad Android (geo fix).", "Applica posizione", "Posizione inviata", "Registrazione schermo", "Registra lo schermo Android in mp4 (max ~175 s).", "Avvia registrazione", "Ferma e salva", "Registrazione salvata: {path}", "Registrazione fallita: {error}", "Registrazione…", "Fallito: {error}"],
        Lang::Ug => ["چاپلاش تاختىسى ماسلاشتۇرۇش", "كومپيۇتېر بىلەن Android ئارىسىدا تېكىست چاپلاش تاختىسىنى ماسلاشتۇرۇش.", "ئۇقتۇرۇشلار", "Android ئۇقتۇرۇشلىرىنى بۇ يەردە ۋە سىستېمىدا كۆرسىتىش.", "ۋاكالەتچى (Clash)", "Android نى يەرلىك Clash/mihomo ۋاكالەتچىسىگە ئۇلاش. 127.0.0.1 بولىدۇ 10.0.2.2.", "Clash تېپىش", "Android غا قوللىنىش", "ئۆچۈرۈش", "Clash {port} ئېغىزىدا تېپىلدى", "يەرلىك ۋاكالەتچى تېپىلمىدى", "ۋاكالەتچى قوللىنىلدى: {addr}", "ۋاكالەتچى ئۆچۈك", "زاپاس / ئەسلىگە كەلتۈرۈش", "Android سانلىق مەلۇماتى + تەڭشەكلەرنى zip قا چىقىرىش ياكى ئەسلىگە كەلتۈرۈش. Android توختىشى كېرەك.", "زاپاس چىقىرىش", "زاپاس كىرگۈزۈش", "ھازىر چىقىرامسىز؟ سانلىق مەلۇمات ۋە تەڭشەكلەر بىر zip تا.", "بۇ زاپاسنى ئەسلىگە كەلتۈرەمسىز؟ ھازىرقى سانلىق مەلۇمات .bak بولۇپ قالىدۇ.", "زاپاس ساقلاندى: {path}", "زاپاس مەغلۇپ: {error}", "ئالدى بىلەن Android نى توختىتىڭ", "جەزملەشتۈرۈش", "بىكار قىلىش", "ئويۇن تۇتقۇچى", "ئويۇن تۇتقۇچلىرىنى Android غا بېرىش. كېيىنكى قوزغىلىشتا كۈچكە ئىگە.", "ئويۇن تۇتقۇچى: {name}", "ئويۇن تۇتقۇچى تېپىلمىدى", "ئورۇن تەقلىد قىلىش", "Android غا GPS ئورنى ئەۋەتىش (geo fix).", "ئورۇننى قوللىنىش", "ئورۇن ئەۋەتىلدى", "ئېكران خاتىرىلەش", "Android ئېكرانىنى mp4 قا خاتىرىلەش (ئەڭ كۆپ ~175 سېكۇنت).", "خاتىرىلەشنى باشلاش", "توختىتىپ ساقلاش", "خاتىرە ساقلاندى: {path}", "خاتىرىلەش مەغلۇپ: {error}", "خاتىرىلىنىۋاتىدۇ…", "مەغلۇپ: {error}"],
        Lang::Bn => ["ক্লিপবোর্ড সিঙ্ক", "কম্পিউটার ও Android-এর মধ্যে টেক্সট ক্লিপবোর্ড সিঙ্ক।", "বিজ্ঞপ্তি", "Android বিজ্ঞপ্তি এখানে ও সিস্টেমে দেখান।", "প্রক্সি (Clash)", "Android-কে স্থানীয় Clash/mihomo প্রক্সিতে যুক্ত করুন। 127.0.0.1 হবে 10.0.2.2।", "Clash খুঁজুন", "Android-এ প্রয়োগ", "বন্ধ করুন", "পোর্ট {port}-এ Clash পাওয়া গেছে", "স্থানীয় প্রক্সি পাওয়া যায়নি", "প্রক্সি চালু: {addr}", "প্রক্সি বন্ধ", "ব্যাকআপ / পুনরুদ্ধার", "Android ডেটা + সেটিংস zip-এ রপ্তানি বা পুনরুদ্ধার। Android বন্ধ থাকতে হবে।", "ব্যাকআপ রপ্তানি", "ব্যাকআপ আমদানি", "এখন রপ্তানি? ডেটা ও সেটিংস এক zip-এ।", "এই ব্যাকআপ পুনরুদ্ধার? বর্তমান ডেটা .bak থাকবে।", "ব্যাকআপ সংরক্ষিত: {path}", "ব্যাকআপ ব্যর্থ: {error}", "আগে Android বন্ধ করুন", "নিশ্চিত", "বাতিল", "গেমপ্যাড", "গেমপ্যাড Android-এ পাঠান। পরের স্টার্টে কার্যকর।", "গেমপ্যাড: {name}", "গেমপ্যাড পাওয়া যায়নি", "অবস্থান সিমুলেশন", "Android-এ GPS অবস্থান পাঠান (geo fix)।", "অবস্থান প্রয়োগ", "অবস্থান পাঠানো হয়েছে", "স্ক্রিন রেকর্ডিং", "Android স্ক্রিন mp4-এ রেকর্ড (সর্বোচ্চ ~175 সেকেন্ড)।", "রেকর্ড শুরু", "থামিয়ে সংরক্ষণ", "রেকর্ডিং সংরক্ষিত: {path}", "রেকর্ডিং ব্যর্থ: {error}", "রেকর্ড হচ্ছে…", "ব্যর্থ: {error}"],
        Lang::Hi => ["क्लिपबोर्ड सिंक", "कंप्यूटर और Android के बीच टेक्स्ट क्लिपबोर्ड सिंक।", "सूचनाएँ", "Android सूचनाएँ यहाँ और सिस्टम में दिखाएँ।", "प्रॉक्सी (Clash)", "Android को स्थानीय Clash/mihomo प्रॉक्सी से जोड़ें। 127.0.0.1 बनेगा 10.0.2.2।", "Clash खोजें", "Android पर लागू करें", "बंद करें", "पोर्ट {port} पर Clash मिला", "स्थानीय प्रॉक्सी नहीं मिला", "प्रॉक्सी लागू: {addr}", "प्रॉक्सी बंद", "बैकअप / पुनर्स्थापना", "Android डेटा + सेटिंग zip में निर्यात या पुनर्स्थापित। Android बंद होना चाहिए।", "बैकअप निर्यात", "बैकअप आयात", "अभी निर्यात? डेटा और सेटिंग एक zip में।", "यह बैकअप पुनर्स्थापित करें? वर्तमान डेटा .bak रहेगा।", "बैकअप सहेजा: {path}", "बैकअप विफल: {error}", "पहले Android बंद करें", "पुष्टि करें", "रद्द करें", "गेमपैड", "गेमपैड Android को दें। अगले स्टार्ट पर लागू।", "गेमपैड: {name}", "गेमपैड नहीं मिला", "स्थान सिमुलेशन", "Android को GPS स्थान भेजें (geo fix)।", "स्थान लागू करें", "स्थान भेजा गया", "स्क्रीन रिकॉर्डिंग", "Android स्क्रीन mp4 में रिकॉर्ड (अधिकतम ~175 सेकंड)।", "रिकॉर्डिंग शुरू", "रोककर सहेजें", "रिकॉर्डिंग सहेजी: {path}", "रिकॉर्डिंग विफल: {error}", "रिकॉर्ड हो रहा है…", "विफल: {error}"],
        Lang::Ms => ["Papan keratan", "Segerakkan papan keratan teks antara komputer dan Android.", "Pemberitahuan", "Tunjuk pemberitahuan Android di sini dan sistem.", "Proksi (Clash)", "Sambung Android ke proksi tempatan Clash/mihomo. 127.0.0.1 jadi 10.0.2.2.", "Kesan Clash", "Guna pada Android", "Matikan", "Clash pada port {port}", "Tiada proksi tempatan", "Proksi digunakan: {addr}", "Proksi mati", "Sandaran / pulih", "Eksport data + tetapan Android ke zip atau pulihkan. Android mesti berhenti.", "Eksport sandaran", "Import sandaran", "Eksport sekarang? Data dan tetapan dalam satu zip.", "Pulihkan sandaran ini? Data semasa kekal sebagai .bak.", "Sandaran disimpan: {path}", "Sandaran gagal: {error}", "Hentikan Android dahulu", "Sahkan", "Batal", "Gamepad", "Hantar gamepad ke Android. Berkesan pada mula seterusnya.", "Gamepad: {name}", "Tiada gamepad dikesan", "Simulasi lokasi", "Hantar kedudukan GPS ke Android (geo fix).", "Guna lokasi", "Lokasi dihantar", "Rakaman skrin", "Rakam skrin Android ke mp4 (maks ~175 s).", "Mula rakaman", "Berhenti dan simpan", "Rakaman disimpan: {path}", "Rakaman gagal: {error}", "Merakam…", "Gagal: {error}"],
        Lang::Kk => ["Алмасу буфері", "Компьютер мен Android арасында мәтін буферін синхрондау.", "Хабарландырулар", "Android хабарландыруларын осында және жүйеде көрсету.", "Прокси (Clash)", "Android-ты жергілікті Clash/mihomo проксиіне қосу. 127.0.0.1 → 10.0.2.2.", "Clash табу", "Android-қа қолдану", "Өшіру", "Clash {port} портында табылды", "Жергілікті прокси табылмады", "Прокси қолданылды: {addr}", "Прокси өшірулі", "Сақтық көшірме", "Android деректері + баптауларын zip-ке экспорттау не қалпына келтіру. Android тоқтауы керек.", "Экспорттау", "Импорттау", "Қазір экспорттау? Деректер мен баптаулар бір zip-те.", "Бұл көшірмені қалпына келтіру? Ағымдағы деректер .bak болып қалады.", "Көшірме сақталды: {path}", "Көшірме сәтсіз: {error}", "Алдымен Android-ты тоқтатыңыз", "Растау", "Болдырмау", "Геймпад", "Геймпадтарды Android-қа беру. Келесі іске қосуда әсер етеді.", "Геймпад: {name}", "Геймпад табылмады", "Орналасу симуляциясы", "Android-қа GPS орнын жіберу (geo fix).", "Орналасуды қолдану", "Орналасу жіберілді", "Экран жазу", "Android экранын mp4-ке жазу (макс. ~175 с).", "Жазуды бастау", "Тоқтатып сақтау", "Жазба сақталды: {path}", "Жазба сәтсіз: {error}", "Жазылып жатыр…", "Сәтсіз: {error}"],
        Lang::KkArab => ["الماسۋ بۋفەرى", "كومپيۋتەر مەن Android اراسىندا ءماتىن بۋفەرىن سينحرونباق.", "حابارلاندىرۋلار", "Android حابارلاندىرۋلارىن وسىندا جانە جۇيەدە كورسەتۋ.", "پروكسي (Clash)", "Android-تى جەرگىلىكتى Clash/mihomo پروكسيىنە قوسۋ. 127.0.0.1 → 10.0.2.2.", "Clash تابۋ", "Android-قا قولدانۋ", "ءوشىرۋ", "Clash {port} پورتىندا تابىلدى", "جەرگىلىكتى پروكسي تابىلمادى", "پروكسي قولدانىلدى: {addr}", "پروكسي ءوشىرۋلى", "ساقتىق كوشىرمە", "Android دەرەكتەرى + باپتاۋلارىن zip-كە ەكسبورتتاۋ نە قالپىنا كەلتىرۋ. Android توقتاۋى كەرەك.", "ەكسبورتتاۋ", "يمپورتتاۋ", "قازىر ەكسبورتتاۋ؟ دەرەكتەر مەن باپتاۋلار ءبىر zip-تە.", "بۇل كوشىرمەنى قالپىنا كەلتىرۋ؟ اعىمداعى دەرەكتەر .bak بولىپ قالادى.", "كوشىرمە ساقتالدى: {path}", "كوشىرمە ساتسىز: {error}", "الدىمەن Android-تى توقتاتىڭىز", "راستاۋ", "بولدىرماۋ", "گەيمپاد", "گەيمپادتاردى Android-قا بەرۋ. كەلەسى ىسكە قوسۋدا اسەر ەتەدى.", "گەيمپاد: {name}", "گەيمپاد تابىلمادى", "ورنالاسۋ سيمۋلياسيا", "Android-قا GPS ورنىن جىبەرۋ (geo fix).", "ورنالاسۋدى قولدانۋ", "ورنالاسۋ جىبەرىلدى", "ەكران جازۋ", "Android ەكرانىن mp4-كە جازۋ (ماكس. ~175 س).", "جازۋدى باستاۋ", "توقتاتىپ ساقتاۋ", "جازبا ساقتالدى: {path}", "جازبا ساتسىز: {error}", "جازىلىپ جاتىر…", "ساتسىز: {error}"],
        Lang::Ar => ["مزامنة الحافظة", "مزامنة حافظة النص بين الكمبيوتر وAndroid.", "الإشعارات", "إظهار إشعارات Android هنا وفي النظام.", "الوكيل (Clash)", "ربط Android بوكيل Clash/mihomo محلي. يصبح 127.0.0.1 هو 10.0.2.2.", "اكتشاف Clash", "تطبيق على Android", "إيقاف", "تم العثور على Clash في المنفذ {port}", "لم يتم العثور على وكيل محلي", "تم تطبيق الوكيل: {addr}", "الوكيل متوقف", "النسخ الاحتياطي / الاستعادة", "تصدير بيانات Android + الإعدادات إلى zip أو الاستعادة. يجب إيقاف Android.", "تصدير النسخة", "استيراد النسخة", "التصدير الآن؟ البيانات والإعدادات في zip واحد.", "استعادة هذه النسخة؟ تبقى البيانات الحالية كـ .bak.", "تم حفظ النسخة: {path}", "فشل النسخ: {error}", "أوقف Android أولاً", "تأكيد", "إلغاء", "يد التحكم", "تمرير يد التحكم إلى Android. يسري عند البدء التالي.", "يد التحكم: {name}", "لم يتم اكتشاف يد تحكم", "محاكاة الموقع", "إرسال موقع GPS إلى Android (geo fix).", "تطبيق الموقع", "تم إرسال الموقع", "تسجيل الشاشة", "تسجيل شاشة Android إلى mp4 (بحد أقصى ~175 ثانية).", "بدء التسجيل", "إيقاف وحفظ", "تم حفظ التسجيل: {path}", "فشل التسجيل: {error}", "جارٍ التسجيل…", "فشل: {error}"],
    };
    let rtl = lang.rtl();
    let v = |i: usize| rtl::visual(r[i], rtl);
    SyncStrings {
        clipboard: v(0),
        clipboard_desc: v(1),
        notifications: v(2),
        notifications_desc: v(3),
        proxy: v(4),
        proxy_desc: v(5),
        proxy_detect: v(6),
        proxy_apply: v(7),
        proxy_off: v(8),
        proxy_found: v(9),
        proxy_none: v(10),
        proxy_applied: v(11),
        proxy_disabled: v(12),
        backup: v(13),
        backup_desc: v(14),
        backup_export: v(15),
        backup_import: v(16),
        backup_confirm_export: v(17),
        backup_confirm_import: v(18),
        backup_done: v(19),
        backup_failed: v(20),
        backup_need_stop: v(21),
        confirm: v(22),
        cancel: v(23),
        gamepad: v(24),
        gamepad_desc: v(25),
        gamepad_found: v(26),
        gamepad_none: v(27),
        location: v(28),
        location_desc: v(29),
        location_apply: v(30),
        location_applied: v(31),
        record: v(32),
        record_desc: v(33),
        record_start: v(34),
        record_stop: v(35),
        record_saved: v(36),
        record_failed: v(37),
        recording: v(38),
        sync_failed: v(39),
    }
}

#[cfg(test)]
mod string_tests {
    #[test]
    fn all_languages_complete() {
        for lang in [
            crate::i18n::Lang::En, crate::i18n::Lang::Zh, crate::i18n::Lang::De,
            crate::i18n::Lang::Es, crate::i18n::Lang::Fr, crate::i18n::Lang::Pt,
            crate::i18n::Lang::Ru, crate::i18n::Lang::It, crate::i18n::Lang::Ug,
            crate::i18n::Lang::Bn, crate::i18n::Lang::Hi, crate::i18n::Lang::Ms,
            crate::i18n::Lang::Kk, crate::i18n::Lang::KkArab, crate::i18n::Lang::Ar,
        ] {
            let s = super::strings(lang);
            assert!(!s.clipboard.is_empty() && !s.proxy.is_empty() && !s.backup.is_empty());
            assert!(!s.gamepad.is_empty() && !s.location.is_empty() && !s.record.is_empty());
        }
    }
}

